// 官网语言切换：中文默认，选择持久化到 localStorage。
const STORAGE_KEY = 'gf.lang';
const SUPPORTED = ['zh-CN', 'en'];

const detect = () => {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved && SUPPORTED.includes(saved)) return saved;
  const languages = navigator.languages ?? [navigator.language ?? ''];
  return languages.some((lang) => lang.toLowerCase().startsWith('zh')) ? 'zh-CN' : 'en';
};

// 版本日志日期：记录真实发布日期，浏览器打开时自动换算为「今天 / 昨天 / 七天内 / 七天之前」，站点无需每天更新。
const parseDay = (value) => {
  const [year, month, day] = value.split('-').map(Number);
  return new Date(year, month - 1, day);
};

const bucketLabel = (diff, lang) => {
  if (lang === 'zh-CN') {
    if (diff <= 0) return '今天';
    if (diff === 1) return '昨天';
    if (diff <= 7) return '七天内';
    return '七天之前';
  }
  if (diff <= 0) return 'today';
  if (diff === 1) return 'yesterday';
  if (diff <= 7) return 'within 7 days';
  return 'more than 7 days ago';
};

const renderReleaseDates = (lang) => {
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  let previousDate = '';
  document.querySelectorAll('.release').forEach((release) => {
    const node = release.querySelector('.release-date [data-date]');
    if (!node) return;
    const raw = node.dataset.date;
    if (!raw) return;
    const date = parseDay(raw);
    const diff = Math.round((today - date) / 86400000);
    const wrap = node.closest('.release-date');
    if (raw === previousDate) {
      // 相同发布日期的连续版本只显示一次
      node.textContent = '';
      if (wrap) wrap.style.display = 'none';
    } else {
      node.textContent = bucketLabel(diff, lang);
      if (wrap) wrap.style.display = '';
    }
    previousDate = raw;
  });
};

const apply = (lang) => {
  document.documentElement.lang = lang;
  const button = document.getElementById('lang-toggle');
  if (button) button.textContent = lang === 'zh-CN' ? 'EN' : '中文';
  document.title =
    lang === 'zh-CN'
      ? 'CobBox 2 · Rust WASM 2D 游戏引擎（开发中）'
      : 'CobBox 2 · Rust WASM 2D game engine (in dev)';
  renderReleaseDates(lang);
};

let current = detect();
apply(current);

document.getElementById('lang-toggle')?.addEventListener('click', () => {
  current = current === 'zh-CN' ? 'en' : 'zh-CN';
  localStorage.setItem(STORAGE_KEY, current);
  apply(current);
});

/* ==========================================================================
   轻量动效：入场编排 + 光斑跟随 + 轻量视差
   - 尊重 prefers-reduced-motion；关闭时不启用隐藏初始态
   - 不依赖任何动画框架；IO 不支持时直接全部可见
   ========================================================================== */

const prefersReducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

const setupMotion = () => {
  if (prefersReducedMotion.matches) return;

  document.documentElement.classList.add('js-motion');

  // 1) 入场编排：按分组错落淡入上浮
  const revealSelectors = [
    '.section-head',
    '.card',
    '.product',
    '.shot',
    '.download-card',
    '.roadmap li',
    '.release',
    '.phone-note',
  ];
  const targets = document.querySelectorAll(revealSelectors.join(', '));
  targets.forEach((el) => el.classList.add('reveal'));

  const reveal = (el, delay) => {
    el.style.transitionDelay = `${delay}ms`;
    el.classList.add('in');
  };

  if (!('IntersectionObserver' in window)) {
    targets.forEach((el) => el.classList.add('in'));
    return;
  }

  const groups = new Map();
  targets.forEach((el) => {
    const parent = el.parentElement;
    if (!groups.has(parent)) groups.set(parent, []);
    groups.get(parent).push(el);
  });

  const observer = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        const el = entry.target;
        const siblings = groups.get(el.parentElement) ?? [el];
        const delay = Math.min(siblings.indexOf(el) * 70, 280);
        reveal(el, delay);
        observer.unobserve(el);
      });
    },
    { threshold: 0.12, rootMargin: '0px 0px -8% 0px' },
  );

  targets.forEach((el) => observer.observe(el));

  // 2) Hero 光斑随指针轻微漂移（仅粗指针设备，rAF 节流）
  const hero = document.querySelector('.hero');
  const blobs = document.querySelectorAll('.hero-bg .blob');
  if (hero && blobs.length && window.matchMedia('(pointer: fine)').matches) {
    let raf = 0;
    const onPointer = (event) => {
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const rect = hero.getBoundingClientRect();
        const cx = rect.left + rect.width / 2;
        const cy = rect.top + rect.height / 2;
        const dx = (event.clientX - cx) / rect.width;
        const dy = (event.clientY - cy) / rect.height;
        blobs.forEach((blob, i) => {
          const depth = (i + 1) * 14;
          blob.style.transform = `translate3d(${(dx * depth).toFixed(1)}px, ${(dy * depth).toFixed(1)}px, 0)`;
        });
      });
    };
    hero.addEventListener('pointermove', onPointer, { passive: true });
  }

  // 3) Hero 截图随滚动轻微视差（幅度很小，避免晕动）
  const heroShot = document.querySelector('.hero-shot');
  if (heroShot) {
    let scrollRaf = 0;
    const onScroll = () => {
      if (scrollRaf) return;
      scrollRaf = requestAnimationFrame(() => {
        scrollRaf = 0;
        const y = window.scrollY;
        if (y < window.innerHeight) {
          heroShot.style.transform = `translateY(${(y * 0.06).toFixed(1)}px)`;
        }
      });
    };
    window.addEventListener('scroll', onScroll, { passive: true });
  }
};

setupMotion();

// 系统动效偏好运行中变化时，移除隐藏态避免内容卡在不可见状态
prefersReducedMotion.addEventListener?.('change', (event) => {
  if (event.matches) {
    document.documentElement.classList.remove('js-motion');
    document.querySelectorAll('.reveal').forEach((el) => el.classList.add('in'));
  }
});
