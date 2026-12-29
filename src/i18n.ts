export type Lang = 'en' | 'fr';

const STORAGE_KEY = 'zconv-lang';

export function getSavedLang(): Lang {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === 'en' || saved === 'fr') return saved;
  return 'fr';
}

export function saveLang(lang: Lang): void {
  localStorage.setItem(STORAGE_KEY, lang);
}

export interface TranslationDict {
  appName: string;
  fileCount: (n: number) => string;
  emptyTitle: string;
  emptySub: string;
  openFiles: string;
  openFolder: string;
  openFilesTip: string;
  openFolderTip: string;
  settingsTip: string;
  encoding: string;
  lossless: string;
  lossy: string;
  sampleRate: string;
  bitDepth: string;
  asSource: string;
  outputTo: string;
  sameFolder: string;
  subfolder: string;
  customFolder: string;
  browse: string;
  preserveStructure: string;
  conflictLabel: string;
  conflictAsk: string;
  conflictOverwrite: string;
  conflictSkip: string;
  conflictRename: string;
  conflictModalTitleSingle: string;
  conflictModalTitleMulti: (n: number) => string;
  conflictModalDescSingle: string;
  conflictModalDescMulti: string;
  conflictNewNameLabel: string;
  conflictBtnRename: string;
  conflictBtnOverwrite: string;
  conflictBtnCancel: string;
  conflictSameSourceBadge: string;
  deleteSource: string;
  deleteSourceWarn: string;
  skipSameFormat: string;
  presetsLabel: string;
  presetFlacUnc: string;
  notifyDoneLabel: string;
  autoCloseLabel: string;
  shiftHint: string;
  exportSettings: string;
  importSettings: string;
  settingsExported: string;
  settingsImported: string;
  settingsImportError: string;
  convertBtn: string;
  stopBtn: string;
  cancelBtn: string;
  closeBtn: string;
  openOutputBtn: string;
  progressTitle: string;
  progressDone: string;
  progressCancelled: string;
  statusQueued: string;
  statusConverting: string;
  statusDone: string;
  statusSkipped: string;
  statusError: string;
  statusCancelled: string;
  threadsAuto: (n: number) => string;
  threadsLabel: (n: number) => string;
  summaryLine: (files: number, size: string, threads: string) => string;
  queueTitle: string;
  queueEmpty: string;
  addMore: string;
  clearQueue: string;
  colFile: string;
  colInfo: string;
  colSize: string;
  settingsTitle: string;
  win11Menu: string;
  classicMenu: string;
  active: string;
  inactive: string;
  install: string;
  uninstall: string;
  prefsHeading: string;
  threadsPref: string;
  preserveTags: string;
  engineHeading: string;
  engineEmbedded: string;
  engineCustom: string;
  engineError: string;
  extInstalled: string;
  extRemoved: string;
  noValidFiles: string;
  customFolderMissing: string;
  conversionDoneToast: (ok: number, fail: number, skip: number) => string;
  conversionCancelledToast: string;
  sizeSaved: (pct: number) => string;
  sizeLarger: (pct: number) => string;
  backToConfig: string;
}

export const TRANSLATIONS: Record<Lang, TranslationDict> = {
  en: {
    appName: 'Z-Converter',
    fileCount: (n) => (n === 1 ? '1 File' : `${n} Files`),
    emptyTitle: 'Drop audio files or a folder here',
    emptySub: 'Convert FLAC, WAV, MP3, M4A, ALAC, AIFF, OGG, Opus, WavPack — fast, lossless & zero bloat.',
    openFiles: 'Open Files',
    openFolder: 'Open Folder',
    openFilesTip: 'Add audio files',
    openFolderTip: 'Add folder recursively',
    settingsTip: 'Settings & Explorer Integration',
    encoding: 'Encoding',
    lossless: 'Lossless',
    lossy: 'Lossy',
    sampleRate: 'Sample Rate',
    bitDepth: 'Bit Depth',
    asSource: 'As Source',
    outputTo: 'Output To',
    sameFolder: 'Same folder as source',
    subfolder: 'Subfolder in source',
    customFolder: 'Custom folder…',
    browse: 'Browse',
    preserveStructure: 'Preserve subfolder structure',
    conflictLabel: 'If file exists',
    conflictAsk: 'Ask',
    conflictOverwrite: 'Overwrite',
    conflictSkip: 'Skip',
    conflictRename: 'Auto-rename',
    conflictModalTitleSingle: 'File already exists',
    conflictModalTitleMulti: (n) => `${n} files already exist`,
    conflictModalDescSingle: 'An output file with this name already exists. What would you like to do?',
    conflictModalDescMulti: 'Some output files already exist. Choose how to handle them:',
    conflictNewNameLabel: 'New filename (if renaming)',
    conflictBtnRename: 'Rename',
    conflictBtnOverwrite: 'Overwrite',
    conflictBtnCancel: 'Cancel',
    conflictSameSourceBadge: 'Same as source',
    deleteSource: 'Delete source after conversion',
    deleteSourceWarn: 'Only deleted after a successful conversion to a different file.',
    skipSameFormat: 'Skip files already in target format',
    presetsLabel: 'Presets:',
    presetFlacUnc: 'FLAC Uncompressed',
    notifyDoneLabel: 'Windows notification when finished',
    autoCloseLabel: 'Auto-close when finished with no errors',
    shiftHint: 'Tip: Hold Shift while right-clicking Z-Converter in Explorer for instant express conversion.',
    exportSettings: 'Export Settings',
    importSettings: 'Import Settings',
    settingsExported: 'Settings exported.',
    settingsImported: 'Settings imported.',
    settingsImportError: 'Invalid settings file.',
    convertBtn: 'Convert >>',
    stopBtn: 'Stop',
    cancelBtn: 'Cancel',
    closeBtn: 'Close',
    openOutputBtn: 'Open Folder',
    progressTitle: 'Converting…',
    progressDone: 'Conversion complete',
    progressCancelled: 'Conversion stopped',
    statusQueued: 'Queued',
    statusConverting: 'Converting',
    statusDone: 'Done',
    statusSkipped: 'Skipped',
    statusError: 'Error',
    statusCancelled: 'Cancelled',
    threadsAuto: (n) => `Auto (${n})`,
    threadsLabel: (n) => (n === 1 ? '1 thread' : `${n} threads`),
    summaryLine: (files, size, threads) => `${files === 1 ? '1 file' : `${files} files`} · ${size} · ${threads}`,
    queueTitle: 'Selected Audio Files',
    queueEmpty: 'No files in queue.',
    addMore: 'Add Files',
    clearQueue: 'Clear All',
    colFile: 'File',
    colInfo: 'Format',
    colSize: 'Size',
    settingsTitle: 'Settings & Explorer Integration',
    win11Menu: 'Windows 11 Context Menu',
    classicMenu: 'Classic Context Menu',
    active: 'Active',
    inactive: 'Inactive',
    install: 'Install',
    uninstall: 'Uninstall',
    prefsHeading: 'Preferences',
    threadsPref: 'Parallel CPU threads',
    preserveTags: 'Preserve ID-Tags & album art',
    engineHeading: 'Encoding Engine',
    engineEmbedded: 'Embedded',
    engineCustom: 'Custom',
    engineError: 'Error',
    extInstalled: 'Explorer integration installed.',
    extRemoved: 'Explorer integration removed.',
    noValidFiles: 'No supported audio files found.',
    customFolderMissing: 'Please choose an output folder first.',
    conversionDoneToast: (ok, fail, skip) => {
      const parts = [`${ok} converted`];
      if (skip > 0) parts.push(`${skip} skipped`);
      if (fail > 0) parts.push(`${fail} failed`);
      return parts.join(' · ');
    },
    conversionCancelledToast: 'Conversion stopped.',
    sizeSaved: (pct) => `-${pct}%`,
    sizeLarger: (pct) => `+${pct}%`,
    backToConfig: 'Configure',
  },
  fr: {
    appName: 'Z-Converter',
    fileCount: (n) => (n === 1 ? '1 fichier' : `${n} fichiers`),
    emptyTitle: 'Déposez vos fichiers audio ou un dossier ici',
    emptySub: 'Convertissez FLAC, WAV, MP3, M4A, ALAC, AIFF, OGG, Opus, WavPack — rapide, sans pub, sans superflu.',
    openFiles: 'Ouvrir fichiers',
    openFolder: 'Ouvrir dossier',
    openFilesTip: 'Ajouter des fichiers audio',
    openFolderTip: 'Ajouter un dossier complet',
    settingsTip: 'Paramètres & intégration Explorateur',
    encoding: 'Encodage',
    lossless: 'Sans perte',
    lossy: 'Compressé',
    sampleRate: 'Fréquence',
    bitDepth: 'Profondeur',
    asSource: 'Source',
    outputTo: 'Sortie vers',
    sameFolder: 'Même dossier que la source',
    subfolder: 'Sous-dossier dans la source',
    customFolder: 'Dossier personnalisé…',
    browse: 'Parcourir',
    preserveStructure: 'Conserver l\'arborescence des sous-dossiers',
    conflictLabel: 'Si le fichier existe',
    conflictAsk: 'Demander',
    conflictOverwrite: 'Écraser',
    conflictSkip: 'Ignorer',
    conflictRename: 'Renommer auto',
    conflictModalTitleSingle: 'Le fichier existe déjà',
    conflictModalTitleMulti: (n) => `${n} fichiers existent déjà`,
    conflictModalDescSingle: 'Un fichier portant ce nom existe déjà dans le dossier de sortie. Que voulez-vous faire ?',
    conflictModalDescMulti: 'Certains fichiers de sortie existent déjà. Choisissez l\'action à appliquer :',
    conflictNewNameLabel: 'Nouveau nom (si renommage)',
    conflictBtnRename: 'Renommer',
    conflictBtnOverwrite: 'Écraser',
    conflictBtnCancel: 'Annuler',
    conflictSameSourceBadge: 'Identique à la source',
    deleteSource: 'Supprimer la source après conversion',
    deleteSourceWarn: 'Supprimé uniquement après une conversion réussie vers un autre fichier.',
    skipSameFormat: 'Ignorer les fichiers déjà au format cible',
    presetsLabel: 'Profils :',
    presetFlacUnc: 'FLAC Non compressé',
    notifyDoneLabel: 'Notification Windows en fin de conversion',
    autoCloseLabel: 'Fermer automatiquement si aucune erreur',
    shiftHint: 'Astuce : maintenez Maj en cliquant sur Z-Converter dans l\'Explorateur pour une conversion express.',
    exportSettings: 'Exporter réglages',
    importSettings: 'Importer réglages',
    settingsExported: 'Réglages exportés.',
    settingsImported: 'Réglages importés.',
    settingsImportError: 'Fichier de réglages invalide.',
    convertBtn: 'Convertir >>',
    stopBtn: 'Arrêter',
    cancelBtn: 'Annuler',
    closeBtn: 'Fermer',
    openOutputBtn: 'Ouvrir le dossier',
    progressTitle: 'Conversion en cours…',
    progressDone: 'Conversion terminée',
    progressCancelled: 'Conversion interrompue',
    statusQueued: 'En attente',
    statusConverting: 'En cours',
    statusDone: 'Terminé',
    statusSkipped: 'Ignoré',
    statusError: 'Erreur',
    statusCancelled: 'Annulé',
    threadsAuto: (n) => `Auto (${n})`,
    threadsLabel: (n) => (n === 1 ? '1 cœur' : `${n} cœurs`),
    summaryLine: (files, size, threads) => `${files === 1 ? '1 fichier' : `${files} fichiers`} · ${size} · ${threads}`,
    queueTitle: 'Fichiers audio sélectionnés',
    queueEmpty: 'Aucun fichier dans la file.',
    addMore: 'Ajouter',
    clearQueue: 'Tout vider',
    colFile: 'Fichier',
    colInfo: 'Format',
    colSize: 'Taille',
    settingsTitle: 'Paramètres & Intégration Explorateur',
    win11Menu: 'Menu contextuel Windows 11',
    classicMenu: 'Menu contextuel classique',
    active: 'Actif',
    inactive: 'Inactif',
    install: 'Installer',
    uninstall: 'Désinstaller',
    prefsHeading: 'Préférences',
    threadsPref: 'Cœurs CPU en parallèle',
    preserveTags: 'Conserver les tags & pochettes',
    engineHeading: 'Moteur d\'encodage',
    engineEmbedded: 'Intégré',
    engineCustom: 'Externe',
    engineError: 'Erreur',
    extInstalled: 'Intégration Explorateur installée.',
    extRemoved: 'Intégration Explorateur désinstallée.',
    noValidFiles: 'Aucun fichier audio compatible trouvé.',
    customFolderMissing: 'Veuillez choisir un dossier de sortie.',
    conversionDoneToast: (ok, fail, skip) => {
      const parts = [`${ok} converti${ok > 1 ? 's' : ''}`];
      if (skip > 0) parts.push(`${skip} ignoré${skip > 1 ? 's' : ''}`);
      if (fail > 0) parts.push(`${fail} erreur${fail > 1 ? 's' : ''}`);
      return parts.join(' · ');
    },
    conversionCancelledToast: 'Conversion arrêtée.',
    sizeSaved: (pct) => `-${pct}%`,
    sizeLarger: (pct) => `+${pct}%`,
    backToConfig: 'Réglages',
  },
};
