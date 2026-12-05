// Taustasijainti. Käyttäjä valitsi yhteisön MIT-lisensoidun liitännäisen 4.12.2026.
import { Capacitor, registerPlugin } from '@capacitor/core';
import { LocalNotifications } from '@capacitor/local-notifications';
import type { BackgroundGeolocationPlugin } from '@capacitor-community/background-geolocation';
import type { Fix } from '../src/index';
import { naytaNopeus } from './nopeusnaytto';
import { storeFused } from './raakadata';

const BackgroundGeolocation = registerPlugin<BackgroundGeolocationPlugin>('BackgroundGeolocation');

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
    },
    (location, error) => {
      if (error) {
        onError(error.code === 'NOT_AUTHORIZED' ? 'Sijaintilupa puuttuu. Salli sijainti asetuksista.' : error.message);
        return;
      }
      if (!location) return;
      // GPS-raakadataloki vain debug-käännöksessä: jokainen piste omalle rivilleen
      // järjestelmälokiin muodossa GPS,aika,lat,lon,tarkkuus,nopeus. Julkaisukäännös ei kirjaa
      // pisteitä, koska GPS-pisteitä ei vielä tallenneta. Raakadatan tallennus on suunniteltu tiedoston
      // tietomalli.md osiossa Raakadata ja issuessa 13. Käyttäjä 5.12.2026: "tee gps raakadata logi
      // jossa jokainen piste on uusi rivi".
      // MODE eikä DEV, koska vite build asettaa NODE_ENV=production myös tilassa
      // development, jolloin DEV on false (Vite: Env Variables and Modes).
      if (import.meta.env.MODE === 'development') {
        console.log(`GPS,${new Date(location.time ?? Date.now()).toISOString()},${location.latitude},${location.longitude},${location.accuracy},${location.speed ?? ''}`);
      }
      // Raakadata: piste tauluun fused, jos lähde on valittu. Segmenttien tallennus ei riipu tästä.
      storeFused(location).catch((e) => console.error('fused', e));
      naytaNopeus(location.speed);
      onFix({ lon: location.longitude, lat: location.latitude, timestamp: location.time ?? Date.now() });
    },
  );
  return () => BackgroundGeolocation.removeWatcher({ id });
}

// Vaihtaa tallennuksen ilmoituksen tekstin. Natiivimetodi on lisätty liitännäiseen patch-packagella.
export const updateNotification = (message: string) =>
  Capacitor.getPlatform() === 'android' ? BackgroundGeolocation.updateNotification({ message }) : Promise.resolve();

export const openLocationSettings = () => BackgroundGeolocation.openSettings();
