// Builds prototype/card-intake.html: the app's own page (ui/index.html, with the scripts
// and stylesheet beside it in ui/) with the demo backend (prototype/demo-backend.js) in
// front of it, so it opens in any browser with sample data. The demo takes its fonts from
// ui/fonts, beside it in this repository. Run it after changing any of those files:
//
//   node prototype/build-demo.cjs
//
// A UI test fails when the demo is out of date.
const fs = require('node:fs');
const path = require('node:path');

const ROOT = path.join(__dirname, '..');
const OUT = path.join(__dirname, 'card-intake.html');
const read = file => fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n');

function build() {
  const page = read(path.join(ROOT, 'ui', 'index.html'));
  const backend = read(path.join(__dirname, 'demo-backend.js')).trimEnd();
  const app = '\n<script>\n';
  const at = page.indexOf(app);
  if (at < 0 || page.indexOf(app, at + 1) >= 0) throw new Error('ui/index.html should have exactly one inline <script>');
  const notice = '<!-- Card Intake demo. Generated from ui/ and prototype/demo-backend.js by ' +
    'prototype/build-demo.cjs: edit those, then run node prototype/build-demo.cjs. -->\n';
  if (!page.startsWith('<!DOCTYPE html>\n')) throw new Error('ui/index.html should start with <!DOCTYPE html>');
  return '<!DOCTYPE html>\n' + notice +
    page.slice('<!DOCTYPE html>\n'.length, at).replace('<title>Card Intake</title>', '<title>Card Intake demo</title>')
      .replace('<link rel="stylesheet" href="fonts/fonts.css">', '<link rel="stylesheet" href="../ui/fonts/fonts.css">')
      .replace('<link rel="stylesheet" href="sony-emulator.css">', () => '<style>\n' + read(path.join(ROOT, 'ui/sony-emulator.css')) + '</style>')
      .replace(/<script src="(sony-menu|sony-mode-dial|sony-customize|sony-screen|sony-emulator|profile-page)\.js"><\/script>/g, (_, name) =>
        '<script>\n' + read(path.join(ROOT, 'ui', name + '.js')).trimEnd() + '\n</script>') +
    '\n<script>\n' + backend + '\n</script>' + page.slice(at);
}

module.exports = { build, OUT };

if (require.main === module) {
  fs.writeFileSync(OUT, build());
  console.log('Wrote ' + path.relative(ROOT, OUT));
}
