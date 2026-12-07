package fi.sujuvuusvilkku.app;

import android.content.ContentValues;
import android.content.Context;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.AudioTimestamp;
import android.media.MediaCodec;
import android.media.MediaFormat;
import android.os.SystemClock;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/**
 * Äänen tallennus FLAC-muodossa kymmenen minuutin tiedostoihin, issue 19.
 *
 * Jokaiselle tiedostolle luodaan oma MediaCodec-kooderi tyypillä audio/flac, jotta jokainen tiedosto saa oman
 * FLAC-otsikon. Androidin kooderi (AOSP media/codec2/components/flac/C2SoftFlacEnc.cpp) antaa ensin otsikon
 * lipulla BUFFER_FLAG_CODEC_CONFIG ja sitten kehykset. Ne kirjoitetaan peräkkäin tiedostoon. MediaMuxer ei tue FLACia.
 * Keskeneräinen tiedosto on nimellä .flac.part ja nimetään valmiina, ja vasta silloin tauluun audio_record lisätään rivi.
 */
class FlacRecorder {

    /** Kymmenen minuutin tiedostot. Päätös 5.12.2026, issue 19. */
    static final long FILE_MS = 10 * 60 * 1000L;
    /** Kooderin oletustaso 5 (C2SoftFlacEnc.h FLAC_COMPRESSION_LEVEL_DEFAULT), issue 19. */
    static final int COMPRESSION_LEVEL = 5;
    private static final long TIMEOUT_US = 10_000;
    /** Loppumerkin odotus 200 × 10 ms = 2 s. Oma ehdotus ilman lähdettä. */
    private static final int EOS_WAIT_POLLS = 200;

    static File dir(Context context) {
        return new File(context.getFilesDir(), "aani");
    }

    private final Context context;
    private final AudioRecord record;
    private final int audioSource;
    private final int sampleRate;
    private final long framesPerFile;

    private MediaCodec codec;
    private FileOutputStream out;
    private File part;
    private long fileFrames;
    private long fileStartFrame;
    private ContentValues pending;
    private final MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();

    FlacRecorder(Context context, AudioRecord record, int audioSource, int sampleRate) {
        this.context = context;
        this.record = record;
        this.audioSource = audioSource;
        this.sampleRate = sampleRate;
        this.framesPerFile = sampleRate * FILE_MS / 1000;
    }

    /** Kirjoittaa näytteet. streamFrame on ensimmäisen näytteen järjestysnumero mikrofonin luvussa. */
    void write(short[] samples, int count, long streamFrame) {
        int offset = 0;
        while (offset < count) {
            if (codec == null) open(streamFrame + offset);
            int n = (int) Math.min(count - offset, framesPerFile - fileFrames);
            queue(samples, offset, n);
            offset += n;
            fileFrames += n;
            if (fileFrames >= framesPerFile) close();
        }
    }

    /** Sulkee keskeneräisen tiedoston ja tallentaa sen. */
    void finish() {
        if (codec != null) close();
    }

    private void open(long startFrame) {
        try {
            File d = dir(context);
            if (!d.isDirectory() && !d.mkdirs()) throw new IOException("aani");
            fileStartFrame = startFrame;
            fileFrames = 0;
            pending = rowFor(startFrame);
            part = new File(d, pending.getAsLong("time") + ".flac.part");
            out = new FileOutputStream(part);
            MediaFormat f = MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_FLAC, sampleRate, 1);
            f.setInteger(MediaFormat.KEY_FLAC_COMPRESSION_LEVEL, COMPRESSION_LEVEL);
            f.setInteger(MediaFormat.KEY_PCM_ENCODING, AudioFormat.ENCODING_PCM_16BIT);
            f.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, MicrophoneService.WINDOW * 2);
            codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_FLAC);
            codec.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            codec.start();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * Tiedoston rivi. framePosition ja nanoTime ovat tiedoston ensimmäisen näytteen järjestysnumero ja sieppausaika
     * käynnistyksestä mitattuna, laskettuna AudioRecord.getTimestamp(TIMEBASE_BOOTTIME)-arvosta. Jos aikaleimaa ei
     * saada, aika on lukuhetken SystemClock.elapsedRealtimeNanos.
     */
    private ContentValues rowFor(long startFrame) {
        AudioTimestamp ts = new AudioTimestamp();
        long nanos;
        if (record.getTimestamp(ts, AudioTimestamp.TIMEBASE_BOOTTIME) == AudioRecord.SUCCESS) {
            nanos = ts.nanoTime + (startFrame - ts.framePosition) * 1_000_000_000L / sampleRate;
        } else {
            nanos = SystemClock.elapsedRealtimeNanos();
        }
        ContentValues v = new ContentValues();
        v.put("time", RaakadataPlugin.timeFromElapsedNanos(nanos));
        v.put("framePosition", startFrame);
        v.put("nanoTime", nanos);
        v.put("audioSource", audioSource);
        v.put("sampleRate", sampleRate);
        return v;
    }

    private void queue(short[] samples, int offset, int count) {
        int done = 0;
        do {
            int index = codec.dequeueInputBuffer(TIMEOUT_US);
            if (index >= 0) {
                ByteBuffer in = codec.getInputBuffer(index);
                in.clear();
                in.order(ByteOrder.LITTLE_ENDIAN);
                int n = Math.min(count - done, in.remaining() / 2);
                in.asShortBuffer().put(samples, offset + done, n);
                long ptsUs = (fileFrames + done) * 1_000_000L / sampleRate;
                done += n;
                codec.queueInputBuffer(index, 0, n * 2, ptsUs, 0);
            }
            drain(false);
        } while (done < count);
    }

    private boolean eosQueued;

    private boolean queueEos() {
        int index = codec.dequeueInputBuffer(TIMEOUT_US);
        if (index < 0) return false;
        codec.queueInputBuffer(index, 0, 0, fileFrames * 1_000_000L / sampleRate, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
        eosQueued = true;
        return true;
    }

    /** Kirjoittaa kooderin tulosteet tiedostoon. Otsikko (BUFFER_FLAG_CODEC_CONFIG) tulee ensin. */
    private boolean drain(boolean untilEos) {
        int idle = 0;
        while (true) {
            int index = codec.dequeueOutputBuffer(info, TIMEOUT_US);
            if (index >= 0) {
                ByteBuffer buf = codec.getOutputBuffer(index);
                if (info.size > 0 && buf != null) {
                    byte[] bytes = new byte[info.size];
                    buf.position(info.offset);
                    buf.get(bytes);
                    try {
                        out.write(bytes);
                    } catch (IOException e) {
                        throw new IllegalStateException(e);
                    }
                }
                codec.releaseOutputBuffer(index, false);
                if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) return true;
            } else if (index == MediaCodec.INFO_TRY_AGAIN_LATER) {
                if (!untilEos) return false;
                // Puhelimessa SM-S938B kooderi ei antanut loppumerkkiä, ja odotus jäi ikuiseksi. Odotus rajataan
                // kahteen sekuntiin, jonka jälkeen tiedosto suljetaan kirjoitetuilla kehyksillä.
                if (++idle > EOS_WAIT_POLLS) return false;
            } else {
                idle = 0;
            }
        }
    }

    private void close() {
        // Loppumerkki syötetään, kun kooderi antaa syöttöpuskurin. drain vapauttaa kooderin puskureita joka kierroksella.
        // Tätä silmukkaa ei ole rajattu ajalla, koska jumia ei ole havaittu. Puhelimessa havaittu jumi koski
        // loppumerkin odotusta, ja se on rajattu drainissa kahteen sekuntiin.
        eosQueued = false;
        while (!eosQueued) {
            queueEos();
            drain(false);
        }
        drain(true);
        codec.stop();
        codec.release();
        codec = null;
        try {
            out.close();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
        File done = new File(part.getParentFile(), part.getName().replace(".flac.part", ".flac"));
        if (!part.renameTo(done)) throw new IllegalStateException("rename");
        pending.put("file", done.getName());
        RaakadataCollector c = RaakadataPlugin.collector;
        // Pysäytys nollaa keruun ennen kuin mikrofonipalvelu sulkee viimeisen tiedoston. Silloin rivi kirjoitetaan
        // suoraan, jotta tiedosto on indeksissä ja säilytyspoisto löytää sen. Codexin katselmointi 7.12.2026.
        if (c != null) c.enqueue(MicrophoneService.RECORD_TABLE, MicrophoneService.RECORD_TABLE, pending);
        else RaakadataPlugin.insertBatch(java.util.Collections.singletonList(
                new RaakadataCollector.Row(MicrophoneService.RECORD_TABLE, MicrophoneService.RECORD_TABLE, pending)));
        pending = null;
        part = null;
    }
}
