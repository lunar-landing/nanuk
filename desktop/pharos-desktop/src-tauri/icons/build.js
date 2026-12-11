// Nanook 壳标构建：bear-source.png（北极熊品牌图）→ 四角圆角遮罩 → 256 基准 PNG → 多尺寸 icon.ico
// 运行：cwd 在本目录，依赖 sharp/png-to-ico（未入库，用 NODE_PATH 指向临时安装目录）
//   NODE_PATH=<sharp 安装目录>/node_modules node build.js
// 圆角半径 RADIUS_PCT = 圆角占边长比例（20% ≈ macOS app icon 档；改这里一键重生成）
const sharp = require('sharp');
const pngToIco = require('png-to-ico').default || require('png-to-ico');
const fs = require('fs');

const RADIUS_PCT = 0.2;
const BASE = 512; // 圆角遮罩在 512 基准上做，缩到小尺寸边缘质量更好

(async () => {
  const radius = Math.round(BASE * RADIUS_PCT);
  const mask = Buffer.from(
    `<svg width="${BASE}" height="${BASE}"><rect x="0" y="0" width="${BASE}" height="${BASE}" rx="${radius}" ry="${radius}" fill="#fff"/></svg>`,
  );
  const rounded = await sharp('bear-source.png')
    .resize(BASE, BASE)
    .composite([{ input: mask, blend: 'dest-in' }])
    .png()
    .toBuffer();
  fs.writeFileSync('nanook-256.png', await sharp(rounded).resize(256, 256).png().toBuffer());
  fs.writeFileSync('bear-512-rounded.png', rounded);

  const sizes = [16, 24, 32, 48, 64, 128, 256];
  const frames = [];
  for (const s of sizes) {
    frames.push(await sharp(rounded).resize(s, s).png().toBuffer());
  }
  const ico = await pngToIco(frames);
  fs.writeFileSync('icon.ico', ico);
  console.log('ico written:', ico.length, 'bytes; radius', radius, '/', BASE);
})();
