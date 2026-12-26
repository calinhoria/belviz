// BelViz for a web page: import this file, not belviz_web.js. See README.md.
import init, { BelViz as Engine, put } from './belviz_web.js';

/** Whether this page may use WebGPU: a recent browser, and https or localhost. */
export const supported = () => typeof navigator !== 'undefined' && !!navigator.gpu;

// Textures and buffers of the preset being made or drawn. The engine only lets go of them, and the browser would keep
// their memory until it cleans up, which is far too late after a few presets.
let owner = null;
let started;
/** Loads the engine, once. */
function start() {
  return started ??= (async () => {
    // wgpu 22 asks for limits by names that browsers have dropped since, which they refuse.
    const ask = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = function (wanted = {}) {
      const known = Object.entries(wanted.requiredLimits || {}).filter(([name]) => name in this.limits);
      return ask.call(this, { ...wanted, requiredLimits: Object.fromEntries(known) });
    };
    for (const make of ['createTexture', 'createBuffer']) {
      const real = GPUDevice.prototype[make];
      GPUDevice.prototype[make] = function (what) { const made = real.call(this, what); owner?.add(made); return made; };
    }
    try { await init(); } catch (e) { started = undefined; throw e; }
  })();
}
const free = (things) => { for (const t of things) t.destroy(); things.clear(); };

export class BelViz {
  #engine; #canvas; #shown = new Set(); #loading = null; #wanted = 0;

  static async create(canvas) {
    await start();
    const viz = new BelViz();
    viz.#canvas = canvas;
    viz.#engine = await Engine.create(canvas);
    return viz;
  }
  /**
   * Loads a preset and shows it; the one on screen goes on until then. `files` are [path, Uint8Array] pairs, the preset
   * itself and what it uses, by their paths beside it. False when another one was asked for in the meantime.
   */
  async show(path, files) {
    const wanted = ++this.#wanted;
    while (this.#loading) await this.#loading.catch(() => {}); // one at a time: they share the files
    if (wanted !== this.#wanted) return false;
    const mine = new Set();
    this.#loading = (async () => {
      for (const [name, bytes] of files) put('preset/' + name, bytes);
      owner = mine;
      try { return await this.#engine.loader().load('preset/' + path); } finally { owner = null; }
    })();
    let scene;
    try { scene = await this.#loading; } catch (e) { free(mine); throw e; } finally { this.#loading = null; }
    if (wanted !== this.#wanted) { scene.free(); free(mine); return false; }
    this.#own(mine, () => this.#engine.show(scene));
    free(this.#shown); this.#shown = mine;
    return true;
  }
  #own(set, work) { const before = owner; owner = set; try { return work(); } finally { owner = before; } }
  /** `time` in seconds, only going up. The picture has the canvas's width and height. */
  draw(time) { this.#engine.resize(this.#canvas.width, this.#canvas.height); this.#own(this.#shown, () => this.#engine.draw(time)); }
  /** Interleaved stereo Float32Array, each sample once. */
  push(pcm, rate) { this.#engine.push(pcm, rate); }
  /** `cover` is the bytes of a PNG, JPEG or WebP picture, or nothing. */
  track({ title = '', artist = '', album = '', seconds = 0, cover } = {}) { this.#own(this.#shown, () => this.#engine.set_track(title, artist, album, Math.round(seconds), cover || new Uint8Array())); }
  /** Whether the song plays or is paused; it plays until told otherwise. */
  playing(yes) { this.#engine.set_playing(!!yes); }
  position(seconds) { this.#engine.set_position(Math.max(0, Math.floor(seconds))); }
}
