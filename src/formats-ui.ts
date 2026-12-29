export type OutputFormatId =
  | 'flac'
  | 'wav'
  | 'mp3'
  | 'm4a_aac'
  | 'alac'
  | 'aiff'
  | 'ogg_vorbis'
  | 'opus'
  | 'wavpack';

export interface QualityOption {
  value: string;
  labelEn: string;
  labelFr: string;
}

export interface FormatDefinition {
  id: OutputFormatId;
  name: string;
  shortTag: string;
  ext: string;
  defaultSubfolder: string;
  lossless: boolean;
  accentColor: string;
  accentBg: string;
  qualityLabelEn: string;
  qualityLabelFr: string;
  supportsBitDepth: boolean;
  bitDepthMode?: 'flac_alac' | 'pcm';
  supportsSampleRate: boolean;
  defaultQuality: string;
  qualityOptions: QualityOption[];
  descEn: string;
  descFr: string;
}

export const FORMAT_DEFS: FormatDefinition[] = [
  {
    id: 'flac',
    name: 'FLAC',
    shortTag: 'FLAC',
    ext: 'flac',
    defaultSubfolder: 'FLAC',
    lossless: true,
    accentColor: '#34d399',
    accentBg: 'rgba(52, 211, 153, 0.14)',
    qualityLabelEn: 'Lossless Encoding',
    qualityLabelFr: 'Compression sans perte',
    supportsBitDepth: true,
    bitDepthMode: 'flac_alac',
    supportsSampleRate: true,
    defaultQuality: '5',
    descEn: 'Free Lossless Audio Codec — bit-exact compression',
    descFr: 'Compression audio sans perte bit à bit',
    qualityOptions: [
      { value: '0', labelEn: 'Level 0 (fastest)', labelFr: 'Niveau 0 (plus rapide)' },
      { value: '1', labelEn: 'Level 1', labelFr: 'Niveau 1' },
      { value: '2', labelEn: 'Level 2', labelFr: 'Niveau 2' },
      { value: '3', labelEn: 'Level 3', labelFr: 'Niveau 3' },
      { value: '4', labelEn: 'Level 4', labelFr: 'Niveau 4' },
      { value: '5', labelEn: 'Level 5 (recommended)', labelFr: 'Niveau 5 (recommandé)' },
      { value: '6', labelEn: 'Level 6', labelFr: 'Niveau 6' },
      { value: '7', labelEn: 'Level 7', labelFr: 'Niveau 7' },
      { value: '8', labelEn: 'Level 8 (highest)', labelFr: 'Niveau 8 (compression max)' },
      { value: 'uncompressed', labelEn: 'Uncompressed', labelFr: 'Non compressé' },
    ],
  },
  {
    id: 'wav',
    name: 'WAV',
    shortTag: 'WAV',
    ext: 'wav',
    defaultSubfolder: 'WAV',
    lossless: true,
    accentColor: '#38bdf8',
    accentBg: 'rgba(56, 189, 248, 0.14)',
    qualityLabelEn: 'PCM Format',
    qualityLabelFr: 'Format PCM',
    supportsBitDepth: false,
    bitDepthMode: 'pcm',
    supportsSampleRate: true,
    defaultQuality: 'source',
    descEn: 'Uncompressed PCM waveform audio with ID3v2 tags',
    descFr: 'Audio PCM non compressé avec tags ID3v2',
    qualityOptions: [
      { value: 'source', labelEn: 'As Source', labelFr: 'Identique à la source' },
      { value: '16', labelEn: '16-bit PCM', labelFr: '16-bit PCM' },
      { value: '24', labelEn: '24-bit PCM', labelFr: '24-bit PCM' },
      { value: '32f', labelEn: '32-bit Float', labelFr: '32-bit Flottant' },
    ],
  },
  {
    id: 'mp3',
    name: 'MP3 (LAME)',
    shortTag: 'MP3',
    ext: 'mp3',
    defaultSubfolder: 'MP3',
    lossless: false,
    accentColor: '#60cdff',
    accentBg: 'rgba(96, 205, 255, 0.14)',
    qualityLabelEn: 'Quality / Bitrate',
    qualityLabelFr: 'Qualité / Débit',
    supportsBitDepth: false,
    supportsSampleRate: true,
    defaultQuality: 'cbr_320',
    descEn: 'Universal compatibility powered by LAME encoder',
    descFr: 'Compatibilité universelle avec encodeur LAME',
    qualityOptions: [
      { value: 'cbr_320', labelEn: 'CBR 320 kbps (maximum)', labelFr: 'CBR 320 kbps (maximum)' },
      { value: 'cbr_256', labelEn: 'CBR 256 kbps', labelFr: 'CBR 256 kbps' },
      { value: 'cbr_192', labelEn: 'CBR 192 kbps', labelFr: 'CBR 192 kbps' },
      { value: 'cbr_128', labelEn: 'CBR 128 kbps', labelFr: 'CBR 128 kbps' },
      { value: 'vbr_0', labelEn: 'VBR V0 (~245 kbps, best)', labelFr: 'VBR V0 (~245 kbps, optimal)' },
      { value: 'vbr_2', labelEn: 'VBR V2 (~190 kbps)', labelFr: 'VBR V2 (~190 kbps)' },
      { value: 'vbr_4', labelEn: 'VBR V4 (~165 kbps)', labelFr: 'VBR V4 (~165 kbps)' },
    ],
  },
  {
    id: 'm4a_aac',
    name: 'M4A (AAC)',
    shortTag: 'AAC',
    ext: 'm4a',
    defaultSubfolder: 'AAC',
    lossless: false,
    accentColor: '#818cf8',
    accentBg: 'rgba(129, 140, 248, 0.14)',
    qualityLabelEn: 'AAC Bitrate',
    qualityLabelFr: 'Débit AAC',
    supportsBitDepth: false,
    supportsSampleRate: true,
    defaultQuality: '256',
    descEn: 'Modern lossy format with crisp highs and small size',
    descFr: 'Format moderne compressé avec excellente fidélité',
    qualityOptions: [
      { value: '320', labelEn: '320 kbps (highest)', labelFr: '320 kbps (maximum)' },
      { value: '256', labelEn: '256 kbps (recommended)', labelFr: '256 kbps (recommandé)' },
      { value: '192', labelEn: '192 kbps', labelFr: '192 kbps' },
      { value: '128', labelEn: '128 kbps', labelFr: '128 kbps' },
      { value: '96', labelEn: '96 kbps (compact)', labelFr: '96 kbps (compact)' },
    ],
  },
  {
    id: 'alac',
    name: 'ALAC (Apple Lossless)',
    shortTag: 'ALAC',
    ext: 'm4a',
    defaultSubfolder: 'ALAC',
    lossless: true,
    accentColor: '#2dd4bf',
    accentBg: 'rgba(45, 212, 191, 0.14)',
    qualityLabelEn: 'Lossless Encoding',
    qualityLabelFr: 'Encodage sans perte',
    supportsBitDepth: true,
    bitDepthMode: 'flac_alac',
    supportsSampleRate: true,
    defaultQuality: 'lossless',
    descEn: 'Bit-exact Apple Lossless container (.m4a)',
    descFr: 'Format Apple sans perte bit à bit (.m4a)',
    qualityOptions: [
      { value: 'lossless', labelEn: 'Lossless (Apple standard)', labelFr: 'Sans perte (standard Apple)' },
    ],
  },
  {
    id: 'aiff',
    name: 'AIFF',
    shortTag: 'AIFF',
    ext: 'aiff',
    defaultSubfolder: 'AIFF',
    lossless: true,
    accentColor: '#67e8f9',
    accentBg: 'rgba(103, 232, 249, 0.14)',
    qualityLabelEn: 'PCM Format',
    qualityLabelFr: 'Format PCM',
    supportsBitDepth: false,
    bitDepthMode: 'pcm',
    supportsSampleRate: true,
    defaultQuality: 'source',
    descEn: 'Uncompressed big-endian PCM with ID3v2 tags',
    descFr: 'Audio PCM non compressé (macOS / DJ) avec ID3v2',
    qualityOptions: [
      { value: 'source', labelEn: 'As Source', labelFr: 'Identique à la source' },
      { value: '16', labelEn: '16-bit PCM', labelFr: '16-bit PCM' },
      { value: '24', labelEn: '24-bit PCM', labelFr: '24-bit PCM' },
      { value: '32f', labelEn: '32-bit Float', labelFr: '32-bit Flottant' },
    ],
  },
  {
    id: 'ogg_vorbis',
    name: 'Ogg Vorbis',
    shortTag: 'OGG',
    ext: 'ogg',
    defaultSubfolder: 'OGG',
    lossless: false,
    accentColor: '#fbbf24',
    accentBg: 'rgba(251, 191, 36, 0.14)',
    qualityLabelEn: 'VBR Quality',
    qualityLabelFr: 'Qualité VBR',
    supportsBitDepth: false,
    supportsSampleRate: true,
    defaultQuality: '6',
    descEn: 'Open-source variable bitrate codec',
    descFr: 'Codec libre à débit variable (VBR)',
    qualityOptions: [
      { value: '10', labelEn: 'Q10 (~500 kbps, max)', labelFr: 'Q10 (~500 kbps, max)' },
      { value: '8', labelEn: 'Q8 (~256 kbps)', labelFr: 'Q8 (~256 kbps)' },
      { value: '6', labelEn: 'Q6 (~192 kbps, recommended)', labelFr: 'Q6 (~192 kbps, recommandé)' },
      { value: '5', labelEn: 'Q5 (~160 kbps)', labelFr: 'Q5 (~160 kbps)' },
      { value: '4', labelEn: 'Q4 (~128 kbps)', labelFr: 'Q4 (~128 kbps)' },
    ],
  },
  {
    id: 'opus',
    name: 'Opus',
    shortTag: 'OPUS',
    ext: 'opus',
    defaultSubfolder: 'Opus',
    lossless: false,
    accentColor: '#c084fc',
    accentBg: 'rgba(192, 132, 252, 0.14)',
    qualityLabelEn: 'Opus Bitrate (VBR)',
    qualityLabelFr: 'Débit Opus (VBR)',
    supportsBitDepth: false,
    supportsSampleRate: true,
    defaultQuality: '192',
    descEn: 'State-of-the-art efficiency for streaming & storage',
    descFr: 'Meilleur ratio qualité/taille pour le stockage moderne',
    qualityOptions: [
      { value: '320', labelEn: '320 kbps (maximum)', labelFr: '320 kbps (maximum)' },
      { value: '256', labelEn: '256 kbps', labelFr: '256 kbps' },
      { value: '192', labelEn: '192 kbps (recommended)', labelFr: '192 kbps (recommandé)' },
      { value: '128', labelEn: '128 kbps (transparent)', labelFr: '128 kbps (transparent)' },
      { value: '96', labelEn: '96 kbps', labelFr: '96 kbps' },
      { value: '64', labelEn: '64 kbps (ultra compact)', labelFr: '64 kbps (ultra compact)' },
    ],
  },
  {
    id: 'wavpack',
    name: 'WavPack',
    shortTag: 'WV',
    ext: 'wv',
    defaultSubfolder: 'WavPack',
    lossless: true,
    accentColor: '#fb7185',
    accentBg: 'rgba(251, 113, 133, 0.14)',
    qualityLabelEn: 'Compression Mode',
    qualityLabelFr: 'Mode de compression',
    supportsBitDepth: false,
    supportsSampleRate: true,
    defaultQuality: '1',
    descEn: 'Fast, flexible lossless archive format (.wv)',
    descFr: 'Format sans perte rapide et polyvalent (.wv)',
    qualityOptions: [
      { value: '0', labelEn: 'Fast (Level 0)', labelFr: 'Rapide (Niveau 0)' },
      { value: '1', labelEn: 'Normal (recommended)', labelFr: 'Normal (recommandé)' },
      { value: '2', labelEn: 'High (Level 2)', labelFr: 'Élevé (Niveau 2)' },
      { value: '3', labelEn: 'Very High (Level 3)', labelFr: 'Très élevé (Niveau 3)' },
    ],
  },
];

export function getFormatDef(id: OutputFormatId): FormatDefinition {
  return FORMAT_DEFS.find((f) => f.id === id) ?? FORMAT_DEFS[0];
}
