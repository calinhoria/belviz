# BelViz in a web page

Needs WebGPU: a recent browser, on https or localhost. MilkDrop presets are not supported here.

`web/build.sh` writes three files to `web/pkg`. Import `belviz.js`:

```js
import { BelViz, supported } from './belviz.js';

const viz = await BelViz.create(canvas);
await viz.show('cabin.belviz', files); // [['cabin.belviz', Uint8Array], ['cabin/scene.png', Uint8Array], ...]
viz.track({ title, artist, album, seconds, cover });
// for each picture:
viz.push(samples, 48000); // interleaved stereo Float32Array, each sample once
viz.draw(performance.now() / 1000);
```

A page has no folders, so the files a preset reads are handed over with it. The picture is as large as the canvas's
`width` and `height`.
