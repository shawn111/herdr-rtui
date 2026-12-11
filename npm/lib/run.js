'use strict';

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const { resolveTarget } = require('./platform');

function runBinary(name) {
  const resolved = resolveTarget();
  if (resolved.error) {
    console.error(resolved.error);
    process.exit(1);
  }
  const bin = path.join(__dirname, '..', 'vendor', resolved.target, name + resolved.exe);
  if (!fs.existsSync(bin)) {
    console.error(
      `herdr-rtui: downloaded binary not found at ${bin}\n` +
        'The postinstall download may have been skipped or failed. Fix:\n' +
        '  npm rebuild herdr-rtui        # re-run the download\n' +
        'or reinstall:\n' +
        '  npm install -g herdr-rtui --foreground-scripts\n' +
        '(Do not set HERDR_RTUI_SKIP_DOWNLOAD=1 unless you provide the binary yourself.)'
    );
    process.exit(1);
  }
  const result = spawnSync(bin, process.argv.slice(2), { stdio: 'inherit' });
  if (result.error) {
    console.error(`herdr-rtui: failed to run ${bin}: ${result.error.message}`);
    process.exit(1);
  }
  if (result.signal) {
    // Re-raise so shells see the same signal the binary died with.
    process.kill(process.pid, result.signal);
    process.exit(1);
  }
  process.exit(result.status === null ? 1 : result.status);
}

module.exports = { runBinary };
