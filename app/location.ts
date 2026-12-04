// Taustasijainti. Käyttäjä valitsi yhteisön MIT-lisensoidun liitännäisen 4.12.2026.
import { Capacitor, registerPlugin } from '@capacitor/core';
import { LocalNotifications } from '@capacitor/local-notifications';
import type { BackgroundGeolocationPlugin } from '@capacitor-community/background-geolocation';
import type { Fix } from '../src/index';

const BackgroundGeolocation = registerPlugin<BackgroundGeolocationPlugin>('BackgroundGeolocation');

/** Etäisyyssuodatin metreinä. Oletus, jonka vaikutus akkuun ja tarkkuuteen pitää mitata. */
const DISTANCE_FILTER_M = 5;

export async function watchLocation(onFix: (fix: Fix) => void, onError: (message: string) => void): Promise<() => Promise<void>> {
  // Android 13 ja uudemmat vaativat ilmoitusluvan, jotta tallennuksen ilmoitus näkyy.
  if (Capacitor.getPlatform() === 'android') {
    const perm = await LocalNotifications.checkPermissions();
    if (perm.display !== 'granted') await LocalNotifications.requestPermissions();
  }
  const id = await BackgroundGeolocation.addWatcher(
    {
      backgroundTitle: 'Sujuvuusvilkku tallentaa matkaa',
      backgroundMessage: 'Sijainti tallentuu vain tähän puhelimeen.',
      requestPermissions: true,
      stale: false,
      distanceFilter: DISTANCE_FILTER_M,
    },
    (location, error) => {
      if (error) {
        onError(error.code === 'NOT_AUTHORIZED' ? 'Sijaintilupa puuttuu. Salli sijainti asetuksista.' : error.message);
        return;
      }
      if (location) onFix({ lon: location.longitude, lat: location.latitude, t: location.time ?? Date.now() });
    },
  );
  return () => BackgroundGeolocation.removeWatcher({ id });
}

export const openLocationSettings = () => BackgroundGeolocation.openSettings();
