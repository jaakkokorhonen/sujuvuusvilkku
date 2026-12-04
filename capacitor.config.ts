import type { CapacitorConfig } from '@capacitor/cli';

const config: CapacitorConfig = {
  appId: 'fi.sujuvuusvilkku.app',
  appName: 'Sujuvuusvilkku',
  webDir: 'dist',
  // Taustasijainnin liitännäinen: estää sijaintipäivitysten pysähtymisen viiden minuutin jälkeen Androidilla.
  android: { useLegacyBridge: true },
  plugins: {
    CapacitorSQLite: { iosDatabaseLocation: 'Library/CapacitorDatabase', androidIsEncryption: false },
  },
};

export default config;
