import { describe, expect, it } from "vitest";
import { linear, parseValue } from "./Fields";
import { canRotate, fit, hit, moved, pick, resized, sizeOf, snap, toBox, turned, type Box } from "./geometry";

const box = (over: Partial<Box> = {}): Box => ({ block: { list: "image", index: 0 }, center: [100, 100], size: [80, 20], rotation: 0, ...over });

describe("geometry", () => {
  it("converts outlines to canvas pixels", () => {
    const b = toBox({ list: "text", index: 1, center: [0.5, 0.25], size: [192, 108], rotation: 1 }, [1920, 1080], [960, 540]);
    expect(b).toEqual({ block: { list: "text", index: 1 }, center: [480, 135], size: [96, 54], rotation: 1 });
  });
  it("hits rotated boxes, thin ones and points", () => {
    expect(hit(box(), [135, 105])).toBe(true);
    expect(hit(box(), [100, 130])).toBe(false);
    expect(hit(box({ rotation: Math.PI / 2 }), [100, 130])).toBe(true);
    expect(hit(box({ rotation: Math.PI / 2 }), [135, 105])).toBe(false);
    expect(hit(box({ size: [80, 1] }), [100, 105])).toBe(true);
    expect(hit(box({ size: [0, 0] }), [110, 105])).toBe(true);
    expect(pick([box(), box({ block: { list: "text", index: 0 } })], [100, 100])?.block.list).toBe("text");
  });
  it("snaps to the middle unless asked not to", () => {
    const box: Box = { block: { list: "image", index: 0 }, center: [100, 50], size: [40, 20], rotation: 0 };
    const grid = { show: true, snap: false, rows: 10 };
    expect(snap(box, [98, 10], [400, 300], grid, false)).toEqual({ by: [100, 10], lines: [200, null] });
    // The left edge, at 80, meets the grid line at 110.
    expect(snap(box, [28, 0], [400, 300], { ...grid, snap: true }, false)).toMatchObject({ by: [30, 0], lines: [110, 60] });
    expect(snap(box, [98, 10], [400, 300], grid, true).by).toEqual([98, 10]);
  });
  it("moves numbers and leaves formulas alone", () => {
    const b = { list: "text", index: 2 } as const;
    expect(moved({ position: [0.5, "0.5+bass"] }, b, [40, 40], [400, 200])).toEqual([{ path: ["text", 2, "position"], value: [0.6, "0.5+bass"] }]);
    expect(moved({ position: ["a", "b"] }, b, [40, 40], [400, 200])).toEqual([]);
    expect(moved({}, b, [40, 0], [400, 200])[0].value).toEqual([0.6, 0.5]);
    expect(moved({ type: "spectrum" }, b, [0, 0], [400, 200])[0].value).toEqual([0.5, 0.9]);
  });
  it("knows which value the corners change", () => {
    expect(sizeOf({ size: "0.2+bass" }, { list: "image", index: 0 })).toBeNull();
    expect(sizeOf({}, { list: "text", index: 0 })).toEqual({ key: "size", value: 32 });
    expect(sizeOf({ type: "circular" }, { list: "waveform", index: 0 })?.key).toBe("radius");
    expect(sizeOf({ type: "spectrum" }, { list: "waveform", index: 0 })?.key).toBe("width");
    expect(sizeOf({}, { list: "particles", index: 0 })).toBeNull();
    expect(resized({ key: "size", value: 84 }, { list: "text", index: 0 }, 0.001)[0].value).toBe(4);
    expect(resized({ key: "size", value: 0.4 }, { list: "image", index: 0 }, 1.5)[0].value).toBe(0.6);
  });
  it("rotates", () => {
    expect(turned(0, 0.02, false)).toBe(0);
    expect(turned(3, 1, false)).toBeCloseTo(4 - 2 * Math.PI, 3);
    expect(turned(0, 0.5, true)).toBeCloseTo(Math.PI / 6, 3);
    expect(canRotate({ rotation: "time" }, { list: "image", index: 0 })).toBe(false);
    expect(canRotate({ type: "circle" }, { list: "shape", index: 0 })).toBe(false);
  });
  it("fits the preview", () => {
    expect(fit([1000, 1000], 16 / 9)).toEqual([1000, 562]);
    expect(fit([1000, 400], 9 / 16)).toEqual([225, 400]);
    expect(fit([300, 200], null)).toEqual([300, 200]);
  });
});
describe("values", () => {
  it("tells numbers from formulas", () => {
    expect([parseValue(" 0.5 "), parseValue("-3"), parseValue("0.4+bass"), parseValue("")]).toEqual([0.5, -3, "0.4+bass", ""]);
  });
  it("uses the engine's color curve", () => {
    expect([linear(0), linear(1)]).toEqual([0, 1]);
    expect(linear(0.5)).toBeCloseTo(0.214, 3);
  });
});
