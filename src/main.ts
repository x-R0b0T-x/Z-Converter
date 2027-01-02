import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';
import { FORMAT_DEFS, getFormatDef, type OutputFormatId } from './formats-ui';
import { getSavedLang, saveLang, TRANSLATIONS, type Lang } from './i18n';
import { zconvLogoSvg } from './logo';

interface AudioFileInfo {
  path: string;
  file_name: string;
  extension: string;
  parent_dir: string;
  relative_dir: string;
  size_bytes: number;
  duration_secs: number;
  bitrate_kbps: number;
  sample_rate_hz: number;
  bit_depth: number;
  channels: number;
  codec_label: string;
  artist: string;
  title: string;
  album: string;
  has_cover: boolean;
}

interface FfmpegInfo {
  path: string;
  version: string;
  source: string;
  cpu_count: number;
  ready: boolean;
  error: string | null;
}

interface ExplorerIntegrationStatus {
  classic_menu_installed: boolean;
  win11_sparse_msix_installed: boolean;
  dll_present: boolean;
  manifest_present: boolean;
  app_dir: string;
  message: string;
}

interface ScriptActionResult {
  ok: boolean;
  output: string;
}

type OutputMode = 'same_folder' | 'subfolder' | 'custom_folder';
type ConflictPolicy = 'ask' | 'overwrite' | 'skip' | 'auto_rename';

interface OutputConflict {
  source_path: string;
  target_path: string;
  file_name: string;
  suggested_stem: string;
  suggested_file_name: string;
  existing_size_bytes: number;
  is_same_as_source: boolean;
}

type FileJobStatus = 'queued' | 'converting' | 'done' | 'skipped' | 'error' | 'cancelled';

interface ProgressEvent {
  index: number;
  total: number;
  path: string;
  output_path: string | null;
  status: FileJobStatus;
  progress: number;
  speed: string;
  input_size: number;
  output_size: number | null;
  message: string | null;
  warning: string | null;
}

interface ConversionSummary {
  total: number;
  succeeded: number;
  skipped: number;
  failed: number;
  cancelled: boolean;
  total_input_bytes: number;
  total_output_bytes: number;
  elapsed_secs: number;
  last_output_dir: string | null;
}

interface InitialSession {
  files: AudioFileInfo[];
  quick_start: boolean;
}

interface PersistedPrefs {
  format: OutputFormatId;
  qualities: Partial<Record<OutputFormatId, string>>;
  bitDepth: string;
  sampleRate: string;
  outputMode: OutputMode;
  subfolderName: string;
  customFolder: string;
  preserveStructure: boolean;
  conflictPolicy: ConflictPolicy;
  maxThreads: number;
  preserveMetadata: boolean;
  skipSameFormat: boolean;
  notifyOnDone: boolean;
  autoCloseOnDone: boolean;
}

const PREFS_KEY = 'zconv-prefs-v2';
const LEGACY_PREFS_KEY = 'zconv-prefs-v1';
const AUDIO_FILTER_EXTS = [
  'flac', 'mp3', 'wav', 'aiff', 'aif', 'aifc', 'm4a', 'mp4', 'm4b', 'aac', 'alac',
  'ogg', 'oga', 'opus', 'spx', 'ape', 'wv', 'mpc', 'dsf', 'tta', 'mka', 'wma', 'asf', 'webm',
];

const appWindow = getCurrentWindow();

let lang: Lang = getSavedLang();
let files: AudioFileInfo[] = [];
let cpuCount = 4;
let isConverting = false;
let inProgressView = false;
let lastOutputDir: string | null = null;
let jobStates: ProgressEvent[] = [];
let lastSummary: ConversionSummary | null = null;
let toastTimer: number | null = null;
let busyCount = 0;

function loadPrefs(): PersistedPrefs {
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<PersistedPrefs>;
      return {
        format: parsed.format ?? 'flac',
        qualities: parsed.qualities ?? {},
        bitDepth: parsed.bitDepth ?? 'source',
        sampleRate: parsed.sampleRate ?? '',
        outputMode: parsed.outputMode ?? 'same_folder',
        subfolderName: parsed.subfolderName ?? '',
        customFolder: parsed.customFolder ?? '',
        preserveStructure: parsed.preserveStructure ?? true,
        conflictPolicy: parsed.conflictPolicy ?? 'ask',
        maxThreads: parsed.maxThreads ?? 0,
        preserveMetadata: parsed.preserveMetadata ?? true,
        skipSameFormat: parsed.skipSameFormat ?? false,
        notifyOnDone: parsed.notifyOnDone ?? true,
        autoCloseOnDone: parsed.autoCloseOnDone ?? false,
      };
    }
    const legacyRaw = localStorage.getItem(LEGACY_PREFS_KEY);
    if (legacyRaw) {
      const parsed = JSON.parse(legacyRaw) as Partial<PersistedPrefs>;
      const migrated: PersistedPrefs = {
        format: parsed.format ?? 'flac',
        qualities: parsed.qualities ?? {},
        bitDepth: parsed.bitDepth ?? 'source',
        sampleRate: parsed.sampleRate ?? '',
        outputMode: parsed.outputMode ?? 'same_folder',
        subfolderName: parsed.subfolderName ?? '',
        customFolder: parsed.customFolder ?? '',
        preserveStructure: parsed.preserveStructure ?? true,
        conflictPolicy: 'ask',
        maxThreads: parsed.maxThreads ?? 0,
        preserveMetadata: parsed.preserveMetadata ?? true,
        skipSameFormat: false,
        notifyOnDone: true,
        autoCloseOnDone: false,
      };
      localStorage.setItem(PREFS_KEY, JSON.stringify(migrated));
      return migrated;
    }
  } catch {
    // ignore corrupt prefs
  }
  return {
    format: 'flac',
    qualities: {},
    bitDepth: 'source',
    sampleRate: '',
    outputMode: 'same_folder',
    subfolderName: '',
    customFolder: '',
    preserveStructure: true,
    conflictPolicy: 'ask',
    maxThreads: 0,
    preserveMetadata: true,
    skipSameFormat: false,
    notifyOnDone: true,
    autoCloseOnDone: false,
  };
}

function isCurrentDiskHeavy(): boolean {
  if (prefs.format === 'wav' || prefs.format === 'aiff') return true;
  if (prefs.format === 'flac' && currentQualityValue() === 'uncompressed') return true;
  return false;
}

function effectiveAutoThreads(): number {
  const cap = isCurrentDiskHeavy() ? 4 : 16;
  return Math.min(cpuCount, cap);
}

interface PresetSpec {
  id: string;
  format: OutputFormatId;
  quality: string;
}

const PRESETS: PresetSpec[] = [
  { id: 'flac_5', format: 'flac', quality: '5' },
  { id: 'flac_unc', format: 'flac', quality: 'uncompressed' },
  { id: 'wav_24', format: 'wav', quality: '24' },
  { id: 'mp3_320', format: 'mp3', quality: 'cbr_320' },
  { id: 'm4a_256', format: 'm4a_aac', quality: '256' },
  { id: 'opus_192', format: 'opus', quality: '192' },
];

function updateActivePresetChips(): void {
  const q = currentQualityValue();
  document.querySelectorAll<HTMLElement>('[data-preset]').forEach((btn) => {
    const pid = btn.getAttribute('data-preset');
    const spec = PRESETS.find((p) => p.id === pid);
    const active =
      !!spec &&
      prefs.format === spec.format &&
      q === spec.quality &&
      prefs.bitDepth === 'source' &&
      prefs.sampleRate === '';
    btn.classList.toggle('active', active);
  });
}

let prefs: PersistedPrefs = loadPrefs();
let deleteSource = false; // Intentionally never persisted for safety

function savePrefs(): void {
  localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
}

function el<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

async function withBusy<T>(fn: () => Promise<T>): Promise<T> {
  busyCount++;
  el('busy-bar').classList.add('active');
  document.body.style.cursor = 'progress';
  try {
    return await fn();
  } finally {
    busyCount = Math.max(0, busyCount - 1);
    if (busyCount === 0) {
      el('busy-bar').classList.remove('active');
      document.body.style.cursor = '';
    }
  }
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

function formatDuration(secs: number): string {
  if (!secs || secs <= 0) return '—';
  const total = Math.round(secs);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

function showToast(msg: string, isError = false): void {
  const toast = el('toast');
  toast.textContent = msg;
  toast.classList.toggle('error', isError);
  toast.classList.remove('hidden');
  if (toastTimer) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => toast.classList.add('hidden'), 3400);
}

function currentQualityValue(): string {
  const fmt = getFormatDef(prefs.format);
  return prefs.qualities[fmt.id] ?? fmt.defaultQuality;
}

function renderFormatMenu(): void {
  const t = TRANSLATIONS[lang];
  const menu = el('format-menu');
  menu.innerHTML = '';

  for (const fmt of FORMAT_DEFS) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'format-option' + (fmt.id === prefs.format ? ' selected' : '');

    const pill = document.createElement('span');
    pill.className = 'fmt-pill';
    pill.textContent = fmt.shortTag;
    pill.style.color = fmt.accentColor;
    pill.style.background = fmt.accentBg;

    const name = document.createElement('span');
    name.className = 'format-option-name';
    name.textContent = fmt.name;

    const kind = document.createElement('span');
    kind.className = 'format-option-kind';
    kind.textContent = fmt.lossless ? t.lossless : t.lossy;

    btn.append(pill, name, kind);
    btn.addEventListener('click', () => {
      const prevFmt = getFormatDef(prefs.format);
      prefs.format = fmt.id;
      if (!prefs.subfolderName || prefs.subfolderName === prevFmt.defaultSubfolder) {
        prefs.subfolderName = fmt.defaultSubfolder;
      }
      savePrefs();
      menu.classList.add('hidden');
      renderEncodingSection();
      renderOutputSection();
    });
    menu.appendChild(btn);
  }
}

function renderEncodingSection(): void {
  const t = TRANSLATIONS[lang];
  const fmt = getFormatDef(prefs.format);

  el('lbl-encoding').textContent = t.encoding;
  const badge = el('format-trigger-badge');
  badge.textContent = fmt.shortTag;
  badge.style.color = fmt.accentColor;
  badge.style.background = fmt.accentBg;

  el('format-trigger-name').textContent = fmt.name;
  el('format-trigger-kind').textContent = fmt.lossless ? t.lossless : t.lossy;

  el('btn-file-count').textContent = t.fileCount(files.length);

  // Quality selector
  el('lbl-quality').textContent = lang === 'fr' ? fmt.qualityLabelFr : fmt.qualityLabelEn;
  const qSel = el<HTMLSelectElement>('select-quality');
  const selectedQ = currentQualityValue();
  qSel.innerHTML = '';
  for (const opt of fmt.qualityOptions) {
    const o = document.createElement('option');
    o.value = opt.value;
    o.textContent = lang === 'fr' ? opt.labelFr : opt.labelEn;
    if (opt.value === selectedQ) o.selected = true;
    qSel.appendChild(o);
  }

  // Bit depth selector (FLAC / ALAC)
  const bdGroup = el('bitdepth-group');
  bdGroup.classList.toggle('hidden', !fmt.supportsBitDepth);
  el('lbl-bitdepth').textContent = t.bitDepth;
  const bdSel = el<HTMLSelectElement>('select-bitdepth');
  bdSel.options[0].textContent = t.asSource;
  bdSel.value = prefs.bitDepth;

  // Sample rate selector
  const srGroup = el('samplerate-group');
  srGroup.classList.toggle('hidden', !fmt.supportsSampleRate);
  el('lbl-samplerate').textContent = t.sampleRate;
  const srSel = el<HTMLSelectElement>('select-samplerate');
  srSel.options[0].textContent = t.asSource;
  srSel.value = prefs.sampleRate;

  el('format-desc').textContent = lang === 'fr' ? fmt.descFr : fmt.descEn;

  // Emblem
  const emblem = el('codec-emblem');
  emblem.style.borderColor = `${fmt.accentColor}44`;
  emblem.style.background = `radial-gradient(circle at 50% 35%, ${fmt.accentBg}, rgba(0,0,0,0.28) 72%)`;
  const tag = el('codec-emblem-tag');
  tag.textContent = fmt.shortTag;
  tag.style.color = fmt.accentColor;
  el('codec-emblem-ext').textContent = `.${fmt.ext}`;
  el('codec-emblem-bars').style.color = fmt.accentColor;

  renderFormatMenu();
  updateActivePresetChips();
}

function renderOutputSection(): void {
  const t = TRANSLATIONS[lang];
  const fmt = getFormatDef(prefs.format);

  el('lbl-output-to').textContent = t.outputTo;
  const modeSel = el<HTMLSelectElement>('select-output-mode');
  modeSel.options[0].textContent = t.sameFolder;
  modeSel.options[1].textContent = t.subfolder;
  modeSel.options[2].textContent = t.customFolder;
  modeSel.value = prefs.outputMode;

  const subInput = el<HTMLInputElement>('input-subfolder');
  const browseBtn = el('btn-browse-out');
  const customRow = el('custom-path-row');
  const preserveWrap = el('preserve-struct-wrap');

  subInput.classList.toggle('hidden', prefs.outputMode !== 'subfolder');
  if (!subInput.value) subInput.value = prefs.subfolderName || fmt.defaultSubfolder;
  browseBtn.classList.toggle('hidden', prefs.outputMode !== 'custom_folder');
  browseBtn.textContent = t.browse;
  customRow.classList.toggle('hidden', prefs.outputMode !== 'custom_folder');
  el<HTMLInputElement>('input-custom-folder').value = prefs.customFolder;

  preserveWrap.classList.toggle('hidden', prefs.outputMode !== 'custom_folder');
  el('lbl-preserve-structure').textContent = t.preserveStructure;
  el<HTMLInputElement>('chk-preserve-structure').checked = prefs.preserveStructure;

  // Conflict policy
  el('lbl-conflict').textContent = t.conflictLabel;
  const cSel = el<HTMLSelectElement>('select-conflict');
  cSel.options[0].textContent = t.conflictAsk;
  cSel.options[1].textContent = t.conflictOverwrite;
  cSel.options[2].textContent = t.conflictSkip;
  cSel.options[3].textContent = t.conflictRename;
  cSel.value = prefs.conflictPolicy;

  // Skip same format
  el('lbl-skip-same-format').textContent = t.skipSameFormat;
  el<HTMLInputElement>('chk-skip-same-format').checked = prefs.skipSameFormat;

  // Delete source
  el('lbl-delete-source').textContent = t.deleteSource;
  el('delete-source-wrap').title = t.deleteSourceWarn;
  const delChk = el<HTMLInputElement>('chk-delete-source');
  delChk.checked = deleteSource;
  el('delete-source-wrap').classList.toggle('is-checked', deleteSource);

  // Path preview
  if (files.length > 0) {
    const sample = files[0];
    const stem = sample.file_name.replace(/\.[^.]+$/, '');
    let dir = sample.parent_dir;
    if (prefs.outputMode === 'subfolder') {
      const sub = (prefs.subfolderName || fmt.defaultSubfolder).trim();
      dir = `${sample.parent_dir}\\${sub}`;
    } else if (prefs.outputMode === 'custom_folder') {
      dir = prefs.customFolder || '...';
      if (prefs.preserveStructure && sample.relative_dir) {
        dir = `${dir}\\${sample.relative_dir}`;
      }
    }
    el('preview-dir').textContent = `${dir}\\`;
    el('preview-file').textContent = `${stem}.${fmt.ext}`;
  } else {
    el('preview-dir').textContent = '';
    el('preview-file').textContent = '';
  }
}

function renderInlineFilesList(): void {
  const t = TRANSLATIONS[lang];
  el('lbl-inline-files').textContent = t.queueTitle;
  el('inline-files-count').textContent = t.fileCount(files.length);

  const listEl = el('inline-files-list');
  listEl.innerHTML = '';

  files.forEach((f, idx) => {
    const row = document.createElement('div');
    row.className = 'inline-file-row';

    const main = document.createElement('div');
    main.className = 'inline-file-main';

    const name = document.createElement('div');
    name.className = 'inline-file-name';
    name.textContent = f.file_name;
    name.title = f.path;

    const metaParts = [f.codec_label];
    if (f.sample_rate_hz > 0) {
      metaParts.push(`${(f.sample_rate_hz / 1000).toFixed(f.sample_rate_hz % 1000 === 0 ? 0 : 1)} kHz`);
    }
    metaParts.push(formatBytes(f.size_bytes));
    const meta = document.createElement('div');
    meta.className = 'inline-file-meta';
    meta.textContent = metaParts.join(' · ');

    main.append(name, meta);

    const delBtn = document.createElement('button');
    delBtn.type = 'button';
    delBtn.className = 'del-btn';
    delBtn.textContent = '×';
    delBtn.addEventListener('click', () => {
      files.splice(idx, 1);
      renderEncodingSection();
      renderOutputSection();
      updateViews();
    });

    row.append(main, delBtn);
    listEl.appendChild(row);
  });
}

function updateViews(): void {
  const t = TRANSLATIONS[lang];
  const hasFiles = files.length > 0;

  el('win-title').textContent = 'v.1.0.1';

  el('empty-state').classList.toggle('hidden', hasFiles);
  el('config-view').classList.toggle('hidden', !hasFiles || inProgressView);
  el('progress-view').classList.toggle('hidden', !hasFiles || !inProgressView);

  if (hasFiles && !inProgressView) {
    renderInlineFilesList();
  }

  const totalBytes = files.reduce((acc, f) => acc + f.size_bytes, 0);
  const threadsText =
    prefs.maxThreads === 0
      ? t.threadsAuto(effectiveAutoThreads())
      : t.threadsLabel(prefs.maxThreads);
  el('footer-summary').textContent = hasFiles
    ? t.summaryLine(files.length, formatBytes(totalBytes), threadsText)
    : '';

  const btnConvert = el<HTMLButtonElement>('btn-convert');
  const btnCancel = el<HTMLButtonElement>('btn-cancel');
  const btnBack = el('btn-back-config');
  const btnOpenOut = el('btn-open-output');

  if (isConverting) {
    btnConvert.classList.add('hidden');
    btnBack.classList.add('hidden');
    btnOpenOut.classList.add('hidden');
    btnCancel.textContent = t.stopBtn;
    btnCancel.classList.remove('btn-primary');
    btnCancel.classList.add('btn-danger');
    btnCancel.disabled = false;
  } else if (inProgressView) {
    btnConvert.classList.add('hidden');
    btnBack.classList.remove('hidden');
    btnBack.textContent = t.backToConfig;
    btnOpenOut.classList.toggle('hidden', !lastOutputDir);
    btnOpenOut.textContent = t.openOutputBtn;
    btnCancel.textContent = t.closeBtn;
    btnCancel.classList.remove('btn-danger');
    btnCancel.classList.add('btn-primary');
    btnCancel.disabled = false;
  } else {
    btnConvert.classList.remove('hidden');
    btnConvert.disabled = !hasFiles;
    btnConvert.textContent = t.convertBtn;
    btnBack.classList.add('hidden');
    btnOpenOut.classList.add('hidden');
    btnCancel.textContent = t.cancelBtn;
    btnCancel.classList.remove('btn-danger', 'btn-primary');
    btnCancel.disabled = false;
  }
}

function applyLanguage(): void {
  const t = TRANSLATIONS[lang];
  el('btn-lang').textContent = lang.toUpperCase();
  el('btn-open-files').title = t.openFilesTip;
  el('btn-open-folder').title = t.openFolderTip;
  el('btn-settings').title = t.settingsTip;

  el('empty-title').textContent = t.emptyTitle;
  el('empty-sub').textContent = t.emptySub;
  el('btn-empty-files').textContent = t.openFiles;
  el('btn-empty-folder').textContent = t.openFolder;

  el('lbl-queue-title').textContent = t.queueTitle;
  el('lbl-col-file').textContent = t.colFile;
  el('lbl-col-info').textContent = t.colInfo;
  el('lbl-col-size').textContent = t.colSize;
  el('btn-queue-add').textContent = t.addMore;
  el('btn-queue-clear').textContent = t.clearQueue;
  el('lbl-queue-close').textContent = t.closeBtn;

  el('lbl-settings-title').textContent = t.settingsTitle;
  el('lbl-presets').textContent = t.presetsLabel;
  el('btn-preset-flac-unc').textContent = t.presetFlacUnc;
  el('lbl-prefs-heading').textContent = t.prefsHeading;
  el('lbl-threads-pref').textContent = t.threadsPref;
  el('lbl-preserve-tags').textContent = t.preserveTags;
  el('lbl-notify-done').textContent = t.notifyDoneLabel;
  el('lbl-auto-close').textContent = t.autoCloseLabel;
  el('lbl-shift-hint').textContent = t.shiftHint;
  el('btn-export-settings').textContent = t.exportSettings;
  el('btn-import-settings').textContent = t.importSettings;
  el('lbl-engine-heading').textContent = t.engineHeading;
  el('btn-install-ext').textContent = t.install;
  el('btn-uninstall-ext').textContent = t.uninstall;

  renderEncodingSection();
  renderOutputSection();
  renderProgressView();
  updateViews();
}

function mergeFiles(incoming: AudioFileInfo[]): void {
  const t = TRANSLATIONS[lang];
  if (incoming.length === 0) {
    showToast(t.noValidFiles, true);
    return;
  }
  const existingKeys = new Set(files.map((f) => f.path.toLowerCase()));
  let added = 0;
  for (const f of incoming) {
    const k = f.path.toLowerCase();
    if (!existingKeys.has(k)) {
      files.push(f);
      existingKeys.add(k);
      added++;
    }
  }
  if (added > 0 && inProgressView && !isConverting) {
    inProgressView = false;
  }
  renderEncodingSection();
  renderOutputSection();
  updateViews();
}

function renderQueueModal(): void {
  const t = TRANSLATIONS[lang];
  const tbody = el('queue-tbody');
  tbody.innerHTML = '';

  if (files.length === 0) {
    const tr = document.createElement('tr');
    const td = document.createElement('td');
    td.colSpan = 4;
    td.style.textAlign = 'center';
    td.style.color = 'var(--text-muted)';
    td.style.padding = '22px';
    td.textContent = t.queueEmpty;
    tr.appendChild(td);
    tbody.appendChild(tr);
    return;
  }

  files.forEach((f, idx) => {
    const tr = document.createElement('tr');

    const tdFile = document.createElement('td');
    const nameDiv = document.createElement('div');
    nameDiv.className = 'q-file-name';
    nameDiv.textContent = f.file_name;
    const dirDiv = document.createElement('div');
    dirDiv.className = 'q-file-dir';
    dirDiv.textContent = f.parent_dir;
    tdFile.append(nameDiv, dirDiv);

    const tdInfo = document.createElement('td');
    const parts = [f.codec_label];
    if (f.sample_rate_hz > 0) parts.push(`${(f.sample_rate_hz / 1000).toFixed(f.sample_rate_hz % 1000 === 0 ? 0 : 1)} kHz`);
    if (f.bitrate_kbps > 0 && f.extension !== 'wav' && f.extension !== 'aiff') {
      parts.push(`${f.bitrate_kbps} kbps`);
    }
    const line1 = document.createElement('div');
    line1.textContent = parts.join(' · ');
    const line2 = document.createElement('div');
    line2.className = 'q-info-sub';
    line2.textContent = formatDuration(f.duration_secs) + (f.has_cover ? ' · Cover' : '');
    tdInfo.append(line1, line2);

    const tdSize = document.createElement('td');
    tdSize.className = 'q-size';
    tdSize.textContent = formatBytes(f.size_bytes);

    const tdDel = document.createElement('td');
    const delBtn = document.createElement('button');
    delBtn.className = 'del-btn';
    delBtn.textContent = '×';
    delBtn.addEventListener('click', () => {
      files.splice(idx, 1);
      renderQueueModal();
      renderEncodingSection();
      renderOutputSection();
      updateViews();
    });
    tdDel.appendChild(delBtn);

    tr.append(tdFile, tdInfo, tdSize, tdDel);
    tbody.appendChild(tr);
  });
}

function renderProgressView(): void {
  const t = TRANSLATIONS[lang];
  const titleEl = el('progress-title');
  const metaEl = el('progress-meta');
  const pctEl = el('progress-pct');
  const fillEl = el('global-fill');
  const statsEl = el('progress-stats');
  const listEl = el('jobs-list');

  if (!inProgressView) return;

  const total = jobStates.length || 1;
  let sumProgress = 0;
  let doneCount = 0;
  let errCount = 0;
  let skipCount = 0;
  let lastSpeed = '';

  for (const j of jobStates) {
    if (j.status === 'done') {
      sumProgress += 1;
      doneCount++;
    } else if (j.status === 'skipped') {
      sumProgress += 1;
      skipCount++;
    } else if (j.status === 'error' || j.status === 'cancelled') {
      sumProgress += 1;
      if (j.status === 'error') errCount++;
    } else if (j.status === 'converting') {
      sumProgress += j.progress;
      if (j.speed) lastSpeed = j.speed;
    }
  }

  const pct = Math.round((sumProgress / total) * 100);
  pctEl.textContent = `${pct}%`;
  fillEl.style.width = `${pct}%`;

  if (isConverting) {
    titleEl.textContent = t.progressTitle;
    metaEl.textContent = lastSpeed ? `${doneCount + skipCount + errCount} / ${total} · ${lastSpeed}` : `${doneCount + skipCount + errCount} / ${total}`;
  } else if (lastSummary?.cancelled) {
    titleEl.textContent = t.progressCancelled;
    metaEl.textContent = `${lastSummary.succeeded} / ${lastSummary.total} · ${lastSummary.elapsed_secs.toFixed(1)}s`;
  } else if (lastSummary) {
    titleEl.textContent = t.progressDone;
    let deltaText = '';
    if (lastSummary.total_input_bytes > 0 && lastSummary.total_output_bytes > 0) {
      const ratio = ((lastSummary.total_output_bytes - lastSummary.total_input_bytes) / lastSummary.total_input_bytes) * 100;
      const pctStr = ratio <= 0 ? t.sizeSaved(Math.round(-ratio)) : t.sizeLarger(Math.round(ratio));
      deltaText = ` · ${formatBytes(lastSummary.total_input_bytes)} → ${formatBytes(lastSummary.total_output_bytes)} (${pctStr})`;
    }
    metaEl.textContent = `${lastSummary.succeeded}/${lastSummary.total} · ${lastSummary.elapsed_secs.toFixed(1)}s${deltaText}`;
  }

  statsEl.textContent = t.conversionDoneToast(doneCount, errCount, skipCount);

  listEl.innerHTML = '';
  for (const j of jobStates) {
    const fileName = j.path.split(/[\\/]/).pop() ?? j.path;
    const item = document.createElement('div');
    item.className = 'job-item';

    const top = document.createElement('div');
    top.className = 'job-top';
    const name = document.createElement('span');
    name.className = 'job-name';
    name.textContent = fileName;

    const badge = document.createElement('span');
    badge.className = `job-badge badge-${j.status}`;
    const statusMap: Record<FileJobStatus, string> = {
      queued: t.statusQueued,
      converting: `${Math.round(j.progress * 100)}%`,
      done: t.statusDone,
      skipped: t.statusSkipped,
      error: t.statusError,
      cancelled: t.statusCancelled,
    };
    badge.textContent = statusMap[j.status];
    top.append(name, badge);

    const track = document.createElement('div');
    track.className = 'job-track';
    const fill = document.createElement('div');
    fill.className = 'job-fill' + (j.status === 'done' ? ' done' : j.status === 'error' ? ' error' : '');
    fill.style.width = `${Math.round(j.progress * 100)}%`;
    track.appendChild(fill);

    const sub = document.createElement('div');
    sub.className = 'job-sub';
    const left = document.createElement('span');
    const right = document.createElement('span');

    if (j.status === 'done' && j.output_size != null && j.input_size > 0) {
      const diff = ((j.output_size - j.input_size) / j.input_size) * 100;
      const pctText = diff <= 0 ? t.sizeSaved(Math.round(-diff)) : t.sizeLarger(Math.round(diff));
      left.textContent = `${formatBytes(j.input_size)} → ${formatBytes(j.output_size)} (${pctText})`;
      if (j.warning) right.textContent = `⚠ ${j.warning}`;
    } else if (j.status === 'converting') {
      left.textContent = j.output_path ? j.output_path.split(/[\\/]/).pop() ?? '' : '';
      right.textContent = j.speed || '';
    } else if (j.status === 'error' && j.message) {
      left.className = 'job-err';
      left.textContent = j.message;
    } else if (j.status === 'skipped' && j.message) {
      left.textContent = j.message;
    }

    sub.append(left, right);
    item.append(top, track, sub);
    listEl.appendChild(item);
  }
}

async function openFilesDialog(): Promise<void> {
  const res = await open({
    multiple: true,
    filters: [{ name: 'Audio', extensions: AUDIO_FILTER_EXTS }],
  });
  if (!res) return;
  const list = Array.isArray(res) ? res : [res];
  if (list.length === 0) return;
  await withBusy(async () => {
    const probed = await invoke<AudioFileInfo[]>('add_paths', { paths: list });
    mergeFiles(probed);
  });
}

async function openFolderDialog(): Promise<void> {
  const res = await open({ directory: true, multiple: false });
  if (!res || typeof res !== 'string') return;
  await withBusy(async () => {
    const probed = await invoke<AudioFileInfo[]>('add_paths', { paths: [res] });
    mergeFiles(probed);
  });
}

async function browseOutputFolder(): Promise<void> {
  const res = await open({ directory: true, multiple: false });
  if (!res || typeof res !== 'string') return;
  prefs.customFolder = res;
  savePrefs();
  renderOutputSection();
}

type ConflictDecision =
  | { action: 'cancel' }
  | { action: 'overwrite' }
  | { action: 'rename'; customStem?: string };

function promptConflictModal(conflicts: OutputConflict[], ext: string): Promise<ConflictDecision> {
  const t = TRANSLATIONS[lang];
  const modal = el('modal-conflict');
  el('lbl-conflict-title').textContent =
    conflicts.length === 1 ? t.conflictModalTitleSingle : t.conflictModalTitleMulti(conflicts.length);
  el('lbl-conflict-desc').textContent =
    conflicts.length === 1 ? t.conflictModalDescSingle : t.conflictModalDescMulti;
  el('btn-conflict-cancel').textContent = t.conflictBtnCancel;
  el('btn-conflict-rename').textContent = t.conflictBtnRename;
  el('btn-conflict-overwrite').textContent = t.conflictBtnOverwrite;

  const list = el('conflict-list');
  list.innerHTML = '';
  for (const c of conflicts) {
    const item = document.createElement('div');
    item.className = 'conflict-item';

    const top = document.createElement('div');
    top.className = 'conflict-item-top';

    const name = document.createElement('span');
    name.className = 'conflict-file-name';
    name.textContent = c.file_name;
    if (c.is_same_as_source) {
      const badge = document.createElement('span');
      badge.className = 'conflict-same-badge';
      badge.textContent = t.conflictSameSourceBadge;
      name.appendChild(badge);
    }

    const sz = document.createElement('span');
    sz.className = 'conflict-size';
    sz.textContent = formatBytes(c.existing_size_bytes);
    top.append(name, sz);

    const sub = document.createElement('div');
    sub.className = 'conflict-item-sub';
    sub.textContent = `→ ${c.suggested_file_name}`;

    item.append(top, sub);
    list.appendChild(item);
  }

  const renameBox = el('conflict-rename-box');
  const stemInput = el<HTMLInputElement>('input-conflict-stem');
  const isSingle = conflicts.length === 1;
  renameBox.classList.toggle('hidden', !isSingle);
  if (isSingle) {
    el('lbl-conflict-newname').textContent = t.conflictNewNameLabel;
    el('conflict-ext-badge').textContent = `.${ext}`;
    stemInput.value = conflicts[0].suggested_stem;
  }

  modal.classList.remove('hidden');
  if (isSingle) {
    window.setTimeout(() => {
      stemInput.focus();
      stemInput.select();
    }, 30);
  }

  return new Promise<ConflictDecision>((resolve) => {
    const btnCancel = el('btn-conflict-cancel');
    const btnX = el('btn-conflict-x');
    const btnRename = el('btn-conflict-rename');
    const btnOverwrite = el('btn-conflict-overwrite');

    const cleanup = (decision: ConflictDecision) => {
      modal.classList.add('hidden');
      btnCancel.removeEventListener('click', onCancel);
      btnX.removeEventListener('click', onCancel);
      btnRename.removeEventListener('click', onRename);
      btnOverwrite.removeEventListener('click', onOverwrite);
      window.removeEventListener('keydown', onKey);
      resolve(decision);
    };

    const onCancel = () => cleanup({ action: 'cancel' });
    const onOverwrite = () => cleanup({ action: 'overwrite' });
    const onRename = () => {
      const customStem = isSingle ? stemInput.value.trim() : undefined;
      cleanup({ action: 'rename', customStem });
    };
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        onCancel();
      } else if (ev.key === 'Enter' && isSingle && document.activeElement === stemInput) {
        ev.preventDefault();
        onRename();
      }
    };

    btnCancel.addEventListener('click', onCancel);
    btnX.addEventListener('click', onCancel);
    btnRename.addEventListener('click', onRename);
    btnOverwrite.addEventListener('click', onOverwrite);
    window.addEventListener('keydown', onKey);
  });
}

async function startConversion(): Promise<void> {
  const t = TRANSLATIONS[lang];
  if (files.length === 0 || isConverting) return;

  if (prefs.outputMode === 'custom_folder' && !prefs.customFolder.trim()) {
    showToast(t.customFolderMissing, true);
    return;
  }

  const fmt = getFormatDef(prefs.format);
  const q = currentQualityValue();

  const customOverrides: Record<string, string> = {};
  let effectiveConflictPolicy: 'overwrite' | 'skip' | 'auto_rename' =
    prefs.conflictPolicy === 'ask' ? 'overwrite' : prefs.conflictPolicy;

  const options = {
    format: fmt.id,
    flac_level: fmt.id === 'flac' ? q : '5',
    mp3_quality: fmt.id === 'mp3' ? q : 'cbr_320',
    wav_bit_depth: fmt.id === 'wav' || fmt.id === 'aiff' ? q : 'source',
    aac_bitrate: fmt.id === 'm4a_aac' ? parseInt(q, 10) : 256,
    ogg_quality: fmt.id === 'ogg_vorbis' ? parseInt(q, 10) : 6,
    opus_bitrate: fmt.id === 'opus' ? parseInt(q, 10) : 192,
    wavpack_level: fmt.id === 'wavpack' ? parseInt(q, 10) : 1,
    bit_depth: fmt.supportsBitDepth ? prefs.bitDepth : 'source',
    sample_rate: prefs.sampleRate ? parseInt(prefs.sampleRate, 10) : null,
    output_mode: prefs.outputMode,
    subfolder_name: prefs.subfolderName || fmt.defaultSubfolder,
    custom_folder: prefs.customFolder,
    preserve_structure: prefs.preserveStructure,
    conflict_policy: effectiveConflictPolicy,
    delete_source: deleteSource,
    preserve_metadata: prefs.preserveMetadata,
    max_threads: prefs.maxThreads,
    skip_same_format: prefs.skipSameFormat,
    custom_stem_overrides: customOverrides,
  };

  if (prefs.conflictPolicy === 'ask') {
    let conflicts: OutputConflict[] = [];
    try {
      conflicts = await invoke<OutputConflict[]>('check_output_conflicts', { files, options });
    } catch (err) {
      showToast(String(err), true);
      return;
    }

    if (conflicts.length > 0) {
      const decision = await promptConflictModal(conflicts, fmt.ext);
      if (decision.action === 'cancel') return;
      if (decision.action === 'overwrite') {
        effectiveConflictPolicy = 'overwrite';
      } else if (decision.action === 'rename') {
        effectiveConflictPolicy = 'auto_rename';
        if (conflicts.length === 1 && decision.customStem) {
          customOverrides[conflicts[0].source_path] = decision.customStem;
        }
      }
      options.conflict_policy = effectiveConflictPolicy;
      options.custom_stem_overrides = customOverrides;
    }
  }

  isConverting = true;
  inProgressView = true;
  lastSummary = null;
  lastOutputDir = null;
  jobStates = files.map((f, idx) => ({
    index: idx,
    total: files.length,
    path: f.path,
    output_path: null,
    status: 'queued',
    progress: 0,
    speed: '',
    input_size: f.size_bytes,
    output_size: null,
    message: null,
    warning: null,
  }));

  el('busy-bar').classList.add('active');
  renderProgressView();
  updateViews();

  try {
    await invoke('start_conversion', { files, options });
  } catch (err) {
    isConverting = false;
    el('busy-bar').classList.remove('active');
    showToast(String(err), true);
    updateViews();
  }
}

async function refreshSettingsModal(): Promise<void> {
  const t = TRANSLATIONS[lang];

  const statusBox = el('integration-status-box');
  statusBox.innerHTML = '';
  const status = await invoke<ExplorerIntegrationStatus>('get_explorer_integration_status');

  const mkRow = (label: string, on: boolean) => {
    const row = document.createElement('div');
    row.className = 'status-row';
    const l = document.createElement('span');
    l.textContent = label;
    const p = document.createElement('span');
    p.className = on ? 'pill-on' : 'pill-off';
    p.textContent = on ? t.active : t.inactive;
    row.append(l, p);
    return row;
  };
  statusBox.append(
    mkRow(t.win11Menu, status.win11_sparse_msix_installed),
    mkRow(t.classicMenu, status.classic_menu_installed),
  );

  // Threads dropdown
  const thrSel = el<HTMLSelectElement>('select-threads');
  thrSel.innerHTML = '';
  const autoOpt = document.createElement('option');
  autoOpt.value = '0';
  autoOpt.textContent = t.threadsAuto(effectiveAutoThreads());
  thrSel.appendChild(autoOpt);
  for (let n = 1; n <= Math.min(cpuCount, 16); n++) {
    const o = document.createElement('option');
    o.value = String(n);
    o.textContent = t.threadsLabel(n);
    thrSel.appendChild(o);
  }
  thrSel.value = String(prefs.maxThreads);

  el<HTMLInputElement>('chk-preserve-tags').checked = prefs.preserveMetadata;
  el<HTMLInputElement>('chk-notify-done').checked = prefs.notifyOnDone;
  el<HTMLInputElement>('chk-auto-close').checked = prefs.autoCloseOnDone;

  // Engine info
  const engineBox = el('engine-info-box');
  const info = await invoke<FfmpegInfo>('get_ffmpeg_info');
  cpuCount = info.cpu_count || cpuCount;
  if (info.ready) {
    const srcLabel = info.source === 'custom' ? t.engineCustom : t.engineEmbedded;
    engineBox.textContent = `[${srcLabel}] ${info.version}\n${info.path}`;
  } else {
    engineBox.textContent = `[${t.engineError}] ${info.error ?? ''}`;
  }
}

async function init(): Promise<void> {
  el('brand-icon').innerHTML = zconvLogoSvg;
  el('empty-logo').innerHTML = zconvLogoSvg;

  // Window controls
  el('btn-win-min').addEventListener('click', () => appWindow.minimize());
  el('btn-win-max').addEventListener('click', () => appWindow.toggleMaximize());
  el('btn-win-close').addEventListener('click', () => appWindow.close());

  // Toolbar
  el('btn-open-files').addEventListener('click', openFilesDialog);
  el('btn-open-folder').addEventListener('click', openFolderDialog);
  el('btn-empty-files').addEventListener('click', openFilesDialog);
  el('btn-empty-folder').addEventListener('click', openFolderDialog);

  el('btn-lang').addEventListener('click', () => {
    lang = lang === 'fr' ? 'en' : 'fr';
    saveLang(lang);
    applyLanguage();
  });

  el('btn-settings').addEventListener('click', async () => {
    el('modal-settings').classList.remove('hidden');
    await withBusy(refreshSettingsModal);
  });

  // Modal close buttons
  document.querySelectorAll<HTMLElement>('[data-close]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.getAttribute('data-close');
      if (id) el(id).classList.add('hidden');
    });
  });

  // Format dropdown
  el('format-trigger').addEventListener('click', (e) => {
    e.stopPropagation();
    el('format-menu').classList.toggle('hidden');
  });
  document.addEventListener('click', (e) => {
    const dd = el('format-dropdown');
    if (!dd.contains(e.target as Node)) {
      el('format-menu').classList.add('hidden');
    }
  });

  // Encoding controls
  el('select-quality').addEventListener('change', (e) => {
    prefs.qualities[prefs.format] = (e.target as HTMLSelectElement).value;
    savePrefs();
    updateActivePresetChips();
    updateViews();
  });
  el('select-bitdepth').addEventListener('change', (e) => {
    prefs.bitDepth = (e.target as HTMLSelectElement).value;
    savePrefs();
    updateActivePresetChips();
  });
  el('select-samplerate').addEventListener('change', (e) => {
    prefs.sampleRate = (e.target as HTMLSelectElement).value;
    savePrefs();
    updateActivePresetChips();
  });

  // Quick 1-click preset chips
  document.querySelectorAll<HTMLElement>('[data-preset]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const pid = btn.getAttribute('data-preset');
      const spec = PRESETS.find((p) => p.id === pid);
      if (!spec) return;
      const prevFmt = getFormatDef(prefs.format);
      prefs.format = spec.format;
      prefs.qualities[spec.format] = spec.quality;
      prefs.bitDepth = 'source';
      prefs.sampleRate = '';
      const nextFmt = getFormatDef(spec.format);
      if (!prefs.subfolderName || prefs.subfolderName === prevFmt.defaultSubfolder) {
        prefs.subfolderName = nextFmt.defaultSubfolder;
      }
      savePrefs();
      renderEncodingSection();
      renderOutputSection();
      updateViews();
    });
  });

  // Output controls
  el('select-output-mode').addEventListener('change', (e) => {
    prefs.outputMode = (e.target as HTMLSelectElement).value as OutputMode;
    if (prefs.outputMode === 'subfolder' && !prefs.subfolderName) {
      prefs.subfolderName = getFormatDef(prefs.format).defaultSubfolder;
    }
    savePrefs();
    renderOutputSection();
  });
  el('input-subfolder').addEventListener('input', (e) => {
    prefs.subfolderName = (e.target as HTMLInputElement).value;
    savePrefs();
    renderOutputSection();
  });
  el('btn-browse-out').addEventListener('click', browseOutputFolder);
  el('chk-preserve-structure').addEventListener('change', (e) => {
    prefs.preserveStructure = (e.target as HTMLInputElement).checked;
    savePrefs();
    renderOutputSection();
  });
  el('select-conflict').addEventListener('change', (e) => {
    prefs.conflictPolicy = (e.target as HTMLSelectElement).value as ConflictPolicy;
    savePrefs();
  });
  el('chk-skip-same-format').addEventListener('change', (e) => {
    prefs.skipSameFormat = (e.target as HTMLInputElement).checked;
    savePrefs();
  });
  el('chk-delete-source').addEventListener('change', (e) => {
    deleteSource = (e.target as HTMLInputElement).checked;
    el('delete-source-wrap').classList.toggle('is-checked', deleteSource);
  });

  // Queue modal
  el('btn-file-count').addEventListener('click', () => {
    renderQueueModal();
    el('modal-queue').classList.remove('hidden');
  });
  el('btn-queue-add').addEventListener('click', async () => {
    await openFilesDialog();
    renderQueueModal();
  });
  el('btn-queue-clear').addEventListener('click', () => {
    files = [];
    inProgressView = false;
    renderQueueModal();
    renderEncodingSection();
    renderOutputSection();
    updateViews();
  });

  // Settings actions
  el('select-threads').addEventListener('change', (e) => {
    prefs.maxThreads = parseInt((e.target as HTMLSelectElement).value, 10) || 0;
    savePrefs();
    updateViews();
  });
  el('chk-preserve-tags').addEventListener('change', (e) => {
    prefs.preserveMetadata = (e.target as HTMLInputElement).checked;
    savePrefs();
  });
  el('chk-notify-done').addEventListener('change', (e) => {
    prefs.notifyOnDone = (e.target as HTMLInputElement).checked;
    savePrefs();
  });
  el('chk-auto-close').addEventListener('change', (e) => {
    prefs.autoCloseOnDone = (e.target as HTMLInputElement).checked;
    savePrefs();
  });
  el('btn-export-settings').addEventListener('click', async () => {
    const t = TRANSLATIONS[lang];
    const dest = await save({
      defaultPath: 'zconv-settings.json',
      filters: [{ name: 'JSON', extensions: ['json'] }],
    });
    if (!dest) return;
    try {
      const payload = JSON.stringify({ lang, prefs }, null, 2);
      await invoke('write_text_file', { path: dest, content: payload });
      showToast(t.settingsExported);
    } catch (err) {
      showToast(String(err), true);
    }
  });
  el('btn-import-settings').addEventListener('click', async () => {
    const t = TRANSLATIONS[lang];
    const src = await open({
      multiple: false,
      filters: [{ name: 'JSON', extensions: ['json'] }],
    });
    if (!src || typeof src !== 'string') return;
    try {
      const raw = await invoke<string>('read_text_file', { path: src });
      const parsed = JSON.parse(raw) as { lang?: Lang; prefs?: Partial<PersistedPrefs> };
      if (!parsed || typeof parsed !== 'object' || !parsed.prefs) {
        throw new Error(t.settingsImportError);
      }
      if (parsed.lang === 'en' || parsed.lang === 'fr') {
        lang = parsed.lang;
        saveLang(lang);
      }
      prefs = { ...prefs, ...parsed.prefs };
      savePrefs();
      applyLanguage();
      await refreshSettingsModal();
      showToast(t.settingsImported);
    } catch {
      showToast(t.settingsImportError, true);
    }
  });
  el('btn-install-ext').addEventListener('click', async () => {
    const t = TRANSLATIONS[lang];
    await withBusy(async () => {
      const res = await invoke<ScriptActionResult>('install_explorer_integration');
      showToast(res.ok ? t.extInstalled : res.output, !res.ok);
      await refreshSettingsModal();
    });
  });
  el('btn-uninstall-ext').addEventListener('click', async () => {
    const t = TRANSLATIONS[lang];
    await withBusy(async () => {
      const res = await invoke<ScriptActionResult>('uninstall_explorer_integration');
      showToast(res.ok ? t.extRemoved : res.output, !res.ok);
      await refreshSettingsModal();
    });
  });

  // Footer
  el('btn-convert').addEventListener('click', startConversion);
  el('btn-back-config').addEventListener('click', () => {
    inProgressView = false;
    updateViews();
  });
  el('btn-open-output').addEventListener('click', async () => {
    if (!lastOutputDir) return;
    try {
      await invoke('open_folder_in_explorer', { path: lastOutputDir });
    } catch (err) {
      showToast(String(err), true);
    }
  });
  el('btn-cancel').addEventListener('click', async () => {
    if (isConverting) {
      await invoke('cancel_conversion');
    } else {
      await appWindow.close();
    }
  });

  // Backend events
  await listen<ProgressEvent>('zconv-progress', (evt) => {
    const p = evt.payload;
    if (p.index >= 0 && p.index < jobStates.length) {
      jobStates[p.index] = p;
      renderProgressView();
    }
  });

  await listen<ConversionSummary>('zconv-done', (evt) => {
    const t = TRANSLATIONS[lang];
    isConverting = false;
    lastSummary = evt.payload;
    lastOutputDir = evt.payload.last_output_dir;
    el('busy-bar').classList.remove('active');
    renderProgressView();
    updateViews();
    if (evt.payload.cancelled) {
      showToast(t.conversionCancelledToast);
    } else {
      const summaryMsg = t.conversionDoneToast(
        evt.payload.succeeded,
        evt.payload.failed,
        evt.payload.skipped,
      );
      showToast(summaryMsg, evt.payload.failed > 0 && evt.payload.succeeded === 0);
      if (prefs.notifyOnDone && (evt.payload.elapsed_secs >= 2.0 || evt.payload.total > 1)) {
        invoke('send_windows_notification', {
          title: 'Z-Converter',
          body: summaryMsg,
        }).catch(() => {});
      }
      if (prefs.autoCloseOnDone && evt.payload.failed === 0 && evt.payload.succeeded > 0) {
        window.setTimeout(() => {
          appWindow.close();
        }, 900);
      }
    }
  });

  await listen<string>('zconv-error', (evt) => {
    showToast(evt.payload, true);
  });

  await listen<AudioFileInfo[]>('zconv-add-files', (evt) => {
    if (!isConverting && evt.payload.length > 0) {
      mergeFiles(evt.payload);
    }
  });

  // Native drag & drop
  await appWindow.onDragDropEvent(async (event) => {
    const emptyEl = el('empty-state');
    if (event.payload.type === 'enter' || event.payload.type === 'over') {
      emptyEl.classList.add('drag-over');
    } else if (event.payload.type === 'leave') {
      emptyEl.classList.remove('drag-over');
    } else if (event.payload.type === 'drop') {
      emptyEl.classList.remove('drag-over');
      if (isConverting) return;
      const dropped = event.payload.paths;
      if (dropped.length > 0) {
        await withBusy(async () => {
          const probed = await invoke<AudioFileInfo[]>('add_paths', { paths: dropped });
          mergeFiles(probed);
        });
      }
    }
  });

  // Initial load
  applyLanguage();
  let shouldQuickStart = false;
  try {
    const [session, ffInfo] = await withBusy(() =>
      Promise.all([
        invoke<InitialSession>('get_initial_session'),
        invoke<FfmpegInfo>('get_ffmpeg_info'),
      ]),
    );
    cpuCount = ffInfo.cpu_count || cpuCount;
    if (session.files.length > 0) {
      files = session.files;
      shouldQuickStart = session.quick_start;
    }
    if (!ffInfo.ready && ffInfo.error) {
      showToast(ffInfo.error, true);
    }
  } catch (err) {
    showToast(String(err), true);
  }
  applyLanguage();
  if (shouldQuickStart && files.length > 0) {
    await startConversion();
  }
}

init();
