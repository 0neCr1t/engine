const path = require('path');
const root = process.env.SD_ROOT || path.resolve(__dirname, '../showdown');
const sim = require(path.join(root, 'dist/sim'));
module.exports = Object.assign({}, sim, { root });
