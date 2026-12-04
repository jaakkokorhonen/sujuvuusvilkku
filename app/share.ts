// Vienti tiedostona puhelimen jakovalikon kautta.
import { Directory, Encoding, Filesystem } from '@capacitor/filesystem';
import { Share } from '@capacitor/share';

export async function shareFile(name: string, content: string, title: string): Promise<void> {
  const { uri } = await Filesystem.writeFile({ path: name, data: content, directory: Directory.Cache, encoding: Encoding.UTF8 });
  await Share.share({ title, files: [uri] });
}
