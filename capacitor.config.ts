import type { CapacitorConfig } from '@capacitor/cli';

const config: CapacitorConfig = {
  appId: 'fi.sujuvuusvilkku.app',
  appName: 'Sujuvuusvilkku',
  webDir: 'dist',
  // Taustasijainnin liitännäinen: estää sijaintipäivitysten pysähtymisen viiden minuutin jälkeen Androidilla.
  // WebView-debuggaus vain testitageissa, julkaisu.md, osio Testiversioiden allekirjoitus. Julkaisutyönkulku asettaa WEBVIEW_DEBUG.
  android: { useLegacyBridge: true, webContentsDebuggingEnabled: process.env.WEBVIEW_DEBUG === 'true' ? true : undefined },
  plugins: {
    // Androidin järjestelmäpalkkien reunukset CSS-muuttujina --safe-area-inset-*, https://capacitorjs.com/docs/apis/system-bars
    SystemBars: { insetsHandling: 'css' },
    CapacitorSQLite: { iosDatabaseLocation: 'Library/CapacitorDatabase', androidIsEncryption: false },
  },
};

export default config;
