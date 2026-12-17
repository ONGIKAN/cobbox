// 官网语言切换：中文默认，选择持久化到 localStorage。
const STORAGE_KEY = 'gf.lang';
const SUPPORTED = ['zh-CN', 'en'];

const detect = () => {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved && SUPPORTED.includes(saved)) return saved;
  const languages = navigator.languages ?? [navigator.language ?? ''];
  return languages.some((lang) => lang.toLowerCase().startsWith('zh')) ? 'zh-CN' : 'en';
};

// 版本日志日期：逐条显示各版本的真实提交时间（北京时间），格式随语言切换。
const MONTHS_EN = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

const formatReleaseDate = (dateStr, timeStr, lang) => {
  const [year, month, day] = dateStr.split('-').map(Number);
  const clock = timeStr ? ` ${timeStr}` : '';
  if (lang === 'en') return `${MONTHS_EN[month - 1]} ${day}, ${year}${clock ? ` ·${clock}` : ''}`;
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}${clock}`;
};

const renderReleaseDates = (lang) => {
  document.querySelectorAll('.release').forEach((release) => {
    const node = release.querySelector('.release-date [data-date]');
    if (!node) return;
    const raw = node.dataset.date;
    if (!raw) return;
    node.textContent = formatReleaseDate(raw, node.dataset.time || '', lang);
    const wrap = node.closest('.release-date');
    if (wrap) wrap.style.display = '';
  });
};

const apply = (lang) => {
  document.documentElement.lang = lang;
  const button = document.getElementById('lang-toggle');
  if (button) button.textContent = lang === 'zh-CN' ? 'EN' : '中文';
  document.title =
    lang === 'zh-CN'
      ? 'CobBox · 轻量 2D 积木游戏创作平台'
      : 'CobBox · a lightweight 2D block game maker';
  renderReleaseDates(lang);
};

let current = detect();
apply(current);

document.getElementById('lang-toggle')?.addEventListener('click', () => {
  current = current === 'zh-CN' ? 'en' : 'zh-CN';
  localStorage.setItem(STORAGE_KEY, current);
  apply(current);
});
