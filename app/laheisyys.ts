// Läheisyys, issue 15 ja tietomalli.md osio "Bluetooth-läheisyys ja Jaccard-luku". X on aika minuutteina,
// Y RSSI:n mediaani ja Z laite klustereittain. Mukana kulkeneet ovat valkoisia ja edessä, Jaccard-klusterit
// värillisiä ja klusterittomat harmaita. Puhelimen liike on vihreä viiva. Piirto vain kosketuksesta ja haettaessa.
import { intlKieli, t } from './kieli';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { Raakadata } from './raakadata';
import { Preferences } from '@capacitor/preferences';
import { parseRetention, RETENTION_KEY } from './raakadata-asetukset';

interface LaheisyysData {
  w0: number;
  nW: number;
  devices: { id: string; n: string; c: number; m: number; obs: [number, number, number][] }[];
  move: [number, number][];
}

/** Okabe–Ito, sama paletti kuin lokinäkymän ryhmävärit. */
const PALETTE = [0xe69f00, 0x56b4e9, 0x009e73, 0xf0e442, 0x0072b2, 0xd55e00, 0xcc79a7];

let renderer: THREE.WebGLRenderer | undefined;

export async function renderLaheisyys(container: HTMLElement) {
  // Näytettävä aika on raakadatan säilytysaika, päätös 6.12.2026.
  const days = parseRetention((await Preferences.get({ key: RETENTION_KEY })).value);
  const to = Date.now();
  const data = (await Raakadata.laheisyys({ from: to - days * 86_400_000, to })) as LaheisyysData;
  draw(container, data, days);
}

function draw(container: HTMLElement, D: LaheisyysData, days: number) {
  renderer?.dispose();
  container.replaceChildren();
  const info = document.createElement('p');
  info.className = 'laheisyys-info';
  const clustered = D.devices.filter((d) => d.c > 0).length;
  const carried = D.devices.filter((d) => d.c === 0).length;
  info.textContent = t('laheisyys.info', { n: D.devices.length, mukana: carried, klustereissa: clustered, paivat: days });
  const tip = document.createElement('p');
  tip.className = 'laheisyys-tieto';
  tip.hidden = true;
  container.append(info, tip);
  if (!D.devices.length) {
    info.textContent = t('laheisyys.tyhja', { paivat: days });
    return;
  }
  const w = container.clientWidth, h = container.clientHeight;
  renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(devicePixelRatio);
  renderer.setSize(w, h);
  container.append(renderer.domElement);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(50, w / h, 1, 5000);
  const X = (m: number) => m - D.nW / 2, Y = (rssi: number) => (rssi + 100) * 1.5, Z = (i: number) => -i * 2;
  // Aloituspaikka tulevaisuuden puolella, katse tuntia ennen uusinta hetkeä, päätös 6.12.2026.
  const now = X(D.nW), mid = -D.devices.length;
  camera.position.set(now + 120, 120, mid);
  const controls = new OrbitControls(camera, renderer.domElement);
  // Yksi sormi siirtää vaakatasossa x- ja z-suunnassa, kaksi sormea kääntää kulmaa vedon suuntaan ja nipistys zoomaa, päätös 6.12.2026.
  controls.touches = { ONE: THREE.TOUCH.PAN, TWO: THREE.TOUCH.DOLLY_ROTATE };
  controls.screenSpacePanning = false;
  controls.target.set(now - 60, 40, mid);
  const n = D.devices.reduce((s, d) => s + d.obs.length, 0);
  const mesh = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 8, 6), new THREE.MeshBasicMaterial(), n);
  const ref: { d: LaheisyysData['devices'][number]; o: [number, number, number] }[] = [];
  const o = new THREE.Object3D(), col = new THREE.Color();
  D.devices.forEach((d, i) =>
    d.obs.forEach((ob) => {
      o.position.set(X(ob[0]), Y(ob[2]), Z(i));
      o.scale.setScalar(0.3 + Math.min(ob[1], 60) / 60);
      o.updateMatrix();
      mesh.setMatrixAt(ref.length, o.matrix);
      col.set(d.c < 0 ? 0x666666 : d.c === 0 ? 0xffffff : PALETTE[(d.c - 1) % PALETTE.length]);
      mesh.setColorAt(ref.length, col);
      ref.push({ d, o: ob });
    }),
  );
  scene.add(mesh);
  const pts = D.move.map(([m, dist]) => new THREE.Vector3(X(m), Math.min(dist, 300) / 5, 4));
  if (pts.length > 1) scene.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({ color: 0x00ff66 })));
  scene.add(new THREE.GridHelper(D.nW, Math.max(1, Math.round(D.nW / 60)), 0x333333, 0x222222));
  const render = () => renderer!.render(scene, camera);
  controls.addEventListener('change', render);
  controls.update();
  // Kahden sormen kiertoele kääntää näkymää pystyakselin ympäri, päätös 6.12.2026.
  let twist: number | undefined;
  const angle = (e: TouchEvent) =>
    Math.atan2(e.touches[1].clientY - e.touches[0].clientY, e.touches[1].clientX - e.touches[0].clientX);
  renderer.domElement.addEventListener('touchstart', (e) => { twist = e.touches.length === 2 ? angle(e) : undefined; });
  renderer.domElement.addEventListener('touchmove', (e) => {
    if (e.touches.length !== 2 || twist === undefined) return;
    const a = angle(e);
    camera.position.sub(controls.target).applyAxisAngle(camera.up, a - twist).add(controls.target);
    twist = a;
    controls.update();
  });
  renderer.domElement.addEventListener('touchend', () => { twist = undefined; });
  // Kaksoisnapautus palauttaa oletuskulman.
  const home = camera.position.clone();
  renderer.domElement.addEventListener('dblclick', () => {
    camera.position.copy(home);
    controls.target.set(now - 60, 40, mid);
    controls.update();
  });
  // Napautus näyttää laitteen tiedot.
  const ray = new THREE.Raycaster(), p = new THREE.Vector2();
  renderer.domElement.addEventListener('click', (e) => {
    const r = renderer!.domElement.getBoundingClientRect();
    p.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
    ray.setFromCamera(p, camera);
    const hit = ray.intersectObject(mesh)[0];
    if (hit?.instanceId === undefined) {
      tip.hidden = true;
      return;
    }
    const { d, o: ob } = ref[hit.instanceId];
    const klusteri = d.c < 0 ? t('laheisyys.eiKlusteria') : d.c === 0 ? t('laheisyys.mukanaKulkeneet') : t('laheisyys.klusteri', { c: d.c });
    const time = new Date(D.w0 + ob[0] * 60_000).toLocaleString(intlKieli(), { day: 'numeric', month: 'numeric', hour: '2-digit', minute: '2-digit' });
    tip.textContent = `${d.id}${d.n ? ' · ' + d.n : ''} · ${t('laheisyys.tieto', { klusteri, aika: time, havaintoja: ob[1], dbm: ob[2], min: d.obs.length, m: d.m })}`;
    tip.hidden = false;
  });
  render();
}
