import { View, div } from 'gpui-kit';
import { h_flex, v_flex } from 'gpui-base';
import { appHome, checking, exec, nextCommand, notify, run, settings, spaces, theme, window } from 'herdr';

const root = `${appHome()}/mods/custom-update`;
const updater = ['C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe',
  '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', `${root}/install-custom-release.ps1`];
const hour = 3600000;
const message = (body, level = 'info') => notify({ title: 'Herdr 定制版', body, level, timeout: 6000 });

function newer(latest, installed) {
  const current = installed.split('.').map(Number);
  const parts = latest.split('.').map(Number);
  const i = parts.findIndex((n, i) => n !== current[i]);
  return i >= 0 && parts[i] > current[i];
}

export default class CustomUpdate extends View {
  init(_props, cx) {
    if (checking()) {
      this.offer = { latest: '0.1.22', installed: '0.1.21' };
      return;
    }
    cx.spawn(async cx => {
      for (;;) if (await nextCommand() === 'check') this.check(cx, true);
    });
    cx.spawn(async cx => {
      await cx.sleep(10000);
      this.check(cx, false);
    });
    cx.timer.every(hour, cx => this.check(cx, false));
  }

  check(cx, manual) {
    if (this.busy) { this.manual ||= manual; return; }
    if (settings().wsl || window()?.platform !== 'windows') {
      if (manual) message('请在本机 Windows 环境中检查更新。');
      return;
    }
    this.busy = true;
    this.manual = manual;
    cx.spawn(async cx => {
      try {
        // Read the installed binary's version, even before the desktop app restarts.
        const result = await exec(updater[0], [...updater.slice(1), '-Check'], { cwd: root, timeout: 55000 });
        const match = /Custom release: v(\d+\.\d+\.\d+)\. Installed: (\d+\.\d+\.\d+)\./.exec(result.stdout);
        if (result.code !== 0 || !match) throw new Error(result.stderr || '无法读取版本信息');
        const [, latest, installed] = match;
        if (!newer(latest, installed)) {
          this.offer = null;
          if (this.manual) message(`已安装 v${installed}，暂无更新。`, 'success');
        } else if (this.manual || localStorage.getItem('shown') !== latest) {
          this.offer = { latest, installed };
          localStorage.setItem('shown', latest);
        }
        cx.notify();
      } catch (error) {
        if (this.manual) message(`检查失败：${String(error).slice(0, 140)}`, 'error');
        else console.warn('custom-update:', String(error));
      } finally { this.busy = false; }
    });
  }

  launch(cx) {
    if (!this.offer || checking()) return;
    const local = spaces().find(s => s.active && s.machine === null);
    if (!local || settings().wsl || window()?.platform !== 'windows') {
      message('请切换到本机 Windows 空间再更新。', 'warning');
      return;
    }
    // A Core-owned terminal survives the mod's exec timeout. Pass only the validated numeric version and recheck it before download.
    run('tab.new', { name: '更新 Herdr 定制版', space: local.id, folder: root, argv: [...updater, '-ExpectedVersion', this.offer.latest] });
    this.offer = null;
    cx.notify();
  }

  render() {
    if (!this.offer) return div();
    const t = theme();
    const button = (id, label, action) => div().id(id).px(10).py(6).rounded(5)
      .bg(t.raised).text_color(id === 'install' ? t.accent : t.muted)
      .cursor_pointer().hover(s => s.bg(t.hover)).on_click((_event, cx) => action(cx)).child(label);
    return v_flex().px(14).py(9).gap(8).text_size(13).text_color(t.foreground)
      .child(div().font_semibold().child(`Herdr 有新版  v${this.offer.installed} → v${this.offer.latest}`))
      .child(div().text_size(12).text_color(t.muted).child('下载并校验定制版，保留光标拖尾。'))
      .child(h_flex().gap(8)
        .child(button('install', '更新定制版', cx => this.launch(cx)))
        .child(button('dismiss', '忽略此版本', cx => { this.offer = null; cx.notify(); })));
  }
}
