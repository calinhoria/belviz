import { expect, test } from "@playwright/test";
import { calls, open } from "./backend";

test.beforeEach(async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  (page as any).errors = errors;
});
test.afterEach(async ({ page }) => expect((page as any).errors).toEqual([]));

const properties = (page: any) => page.getByRole("complementary", { name: "Properties" });
async function center(page: any) {
  const r = await page.getByTestId("selection").boundingBox();
  return [r.x + r.width / 2, r.y + r.height / 2];
}

test("layers show components with their effects", async ({ page }) => {
  await open(page);
  const names = await page.getByRole("navigation", { name: "Layers" }).locator("[data-testid^=layer] button:first-child").allInnerTexts();
  expect(names).toEqual(["artist", "Fire", "title", "Fire", "cover", "Fire", "Scene", "Fire"]);
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  await expect(properties(page).getByRole("heading", { name: "cover" })).toBeVisible();
  await expect(page.getByTestId("selection")).toBeVisible();
});

test("clicking the picture selects what is there", async ({ page }) => {
  await open(page);
  const c = (await page.getByTestId("canvas").boundingBox())!;
  await page.mouse.click(c.x + c.width * 0.5, c.y + c.height * 0.33);
  await expect(properties(page).getByRole("heading", { name: "cover" })).toBeVisible();
  await page.mouse.click(c.x + c.width * 0.5, c.y + c.height * 0.665);
  await expect(properties(page).getByRole("heading", { name: "title" })).toBeVisible();
  await page.mouse.click(c.x + 5, c.y + 5);
  await expect(properties(page).getByRole("heading", { name: "Scene" })).toBeVisible();
});

test("dragging moves, snaps to the middle and is one step", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  const c = (await page.getByTestId("canvas").boundingBox())!;
  const [x, y] = await center(page);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y + 40, { steps: 8 });
  await page.mouse.move(x + 100, y + 60, { steps: 8 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0].value[0]).toBeCloseTo(0.5 + 100 / c.width, 2);
  const sets = await calls(page, "set");
  expect(sets.at(-1).edits[0].value[1]).toBeCloseTo(0.33 + 60 / c.height, 2);
  expect(new Set(sets.map((s) => s.gesture)).size).toBe(1);
  // Back near the middle: it sticks exactly.
  await expect.poll(async () => (await center(page))[0]).toBeCloseTo(x + 100, 0);
  await page.mouse.move(x + 100, y + 60);
  await page.mouse.down();
  await page.mouse.move(x + 3, y + 60, { steps: 8 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0].value[0]).toBe(0.5);
});

test("corner handles resize and the round one rotates", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  const box = (await page.getByTestId("selection").boundingBox())!;
  await page.mouse.move(box.x + box.width, box.y + box.height);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 1.25, box.y + box.height * 1.25, { steps: 12 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0]).toMatchObject({ path: ["image", 0, "size"] });
  const size = (await calls(page, "set")).at(-1)!.edits[0].value;
  expect(size).toBeGreaterThan(0.48);
  expect(size).toBeLessThan(0.52);
  const turn = (await page.getByTestId("turn").boundingBox())!;
  const [x, y] = await center(page);
  await page.mouse.move(turn.x + turn.width / 2, turn.y + turn.height / 2);
  await page.mouse.down();
  await page.mouse.move(x + 150, y, { steps: 12 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0].value).toBeCloseTo(Math.PI / 2, 1);
});

test("keys move, duplicate and delete", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-text-0").getByRole("button").first().click();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Shift+ArrowDown");
  await expect.poll(async () => (await calls(page, "set")).length).toBe(2);
  const sets = await calls(page, "set");
  expect(sets[1].edits[0].value).toEqual([0.5005, 0.6743]);
  expect(sets[0].gesture).toBe(sets[1].gesture);
  await page.evaluate(() => (window as any).emitEvent("menu", "duplicate"));
  await expect(page.getByTestId("layer-text-2")).toBeVisible();
  await page.keyboard.press("Backspace");
  await expect(page.getByTestId("layer-text-2")).toHaveCount(0);
});

test("several layers are moved, copied, hidden and deleted together", async ({ page }) => {
  await open(page);
  const row = (id: string) => page.getByTestId(id).getByRole("button").first();
  await row("layer-image-0").click();
  await row("layer-text-0").click({ modifiers: ["Meta"] });
  await expect(properties(page).getByRole("heading", { name: "2 layers selected" })).toBeVisible();
  await expect(page.getByTestId("selection")).toHaveCount(2);
  const c = (await page.getByTestId("canvas").boundingBox())!;
  await page.mouse.move(c.x + c.width * 0.5, c.y + c.height * 0.33);
  await page.mouse.down();
  await page.mouse.move(c.x + c.width * 0.7, c.y + c.height * 0.4, { steps: 8 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits.map((e: any) => e.path[0]).sort()).toEqual(["image", "text"]);
  await page.keyboard.press("ArrowLeft");
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits.length).toBe(2);
  await properties(page).getByRole("button", { name: "Hide while editing" }).click();
  await expect(page.getByRole("button", { name: "Show title" })).toBeVisible();
  await properties(page).getByRole("button", { name: "Show" }).click();
  await page.evaluate(() => (window as any).emitEvent("menu", "duplicate"));
  await expect(page.getByTestId("layer-image-1")).toBeVisible();
  await expect(properties(page).getByRole("heading", { name: "2 layers selected" })).toBeVisible();
  await page.keyboard.press("Delete");
  await expect(page.getByTestId("layer-image-1")).toHaveCount(0);
  await expect(page.getByTestId("layer-text-2")).toHaveCount(0);
  expect(await calls(page, "remove")).toHaveLength(1);
  // Shift selects everything between two rows; a plain click only one.
  await row("layer-text-1").click();
  await row("layer-image-0").click({ modifiers: ["Shift"] });
  await expect(properties(page).getByRole("heading", { name: "5 layers selected" })).toBeVisible();
  await page.screenshot({ path: `${process.env.SHOTS ?? "test-results"}/several.png` });
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("selection")).toHaveCount(0);
  // Shift adds and removes in the picture too.
  await page.mouse.click(c.x + c.width * 0.7, c.y + c.height * 0.4);
  await page.keyboard.down("Shift");
  await page.mouse.click(c.x + c.width * 0.7, c.y + c.height * 0.74);
  await expect(page.getByTestId("selection")).toHaveCount(2);
  await page.mouse.click(c.x + c.width * 0.7, c.y + c.height * 0.74);
  await page.keyboard.up("Shift");
  await expect(page.getByTestId("selection")).toHaveCount(1);
});

test("rows have copy and delete buttons, and the last drawn is first", async ({ page }) => {
  await open(page, (view: any) => {
    view.doc.effect.push({ type: "smoke" }, { type: "glass", apply_to: "cover" }, { type: "wood", apply_to: "cover", layer: "back" });
  });
  const names = () => page.getByRole("navigation", { name: "Layers" }).locator("[data-testid^=layer] button:first-child > span:first-of-type").allInnerTexts();
  // Smoke covers everything. Wood is behind the cover, glass over its fire.
  expect(await names()).toEqual(["Smoke", "artist", "Fire", "title", "Fire", "cover", "Glass", "Fire", "Wood", "Fire"]);
  await page.getByTestId("layer-text-0").hover();
  await page.getByRole("button", { name: "Duplicate title" }).click();
  await expect(page.getByTestId("layer-text-2")).toBeVisible();
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  await page.getByTestId("layer-text-0").hover();
  await page.getByTestId("layer-text-0").getByRole("button", { name: "Delete title" }).click();
  await expect(page.getByTestId("layer-text-2")).toHaveCount(0);
  // What was selected stays selected.
  await expect(properties(page).getByRole("heading", { name: "cover" })).toBeVisible();
  await page.getByTestId("layer-effect-3").hover();
  await expect(page.getByRole("button", { name: "Duplicate Smoke" })).toHaveCount(0);
  await page.screenshot({ path: `${process.env.SHOTS ?? "test-results"}/rows.png` });
});

test("numbers, formulas and errors", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  const size = properties(page).getByRole("textbox", { name: "Size" });
  await size.fill("0.5");
  await size.press("Enter");
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0]).toEqual({ path: ["image", 0, "size"], value: 0.5 });
  await page.getByRole("button", { name: "Use a formula for size" }).click();
  await expect(size).toHaveValue("0.5");
  await size.pressSequentially("+0.1*");
  await page.getByRole("button", { name: "bass", exact: true }).click();
  await expect(size).toHaveValue("0.5+0.1*bass");
  await size.press("Enter");
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0].value).toBe("0.5+0.1*bass");
  await size.fill("nope");
  await size.press("Enter");
  await expect(properties(page).getByRole("alert")).toHaveText("unknown variable nope");
  await expect(size).toHaveValue("nope");
  await size.press("Escape");
  await expect(size).toHaveValue("0.5+0.1*bass");
  await page.getByRole("button", { name: "Use a fixed size" }).click();
  await expect.poll(async () => (await calls(page, "set")).at(-1)?.edits[0].value).toBe(0.5);
});

test("escape does not apply text", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-text-0").getByRole("button").first().click();
  const text = properties(page).getByRole("textbox", { name: "Text", exact: true });
  await text.fill("changed");
  await text.press("Escape");
  await expect(text).toHaveValue("${track.title}");
  expect(await calls(page, "set")).toEqual([]);
});

test("a slider drag is one undo step", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  const thumb = (await page.getByRole("slider", { name: "Opacity" }).first().boundingBox())!;
  await page.mouse.move(thumb.x + 6, thumb.y + 6);
  await page.mouse.down();
  await page.mouse.move(thumb.x - 40, thumb.y + 6, { steps: 20 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "set")).length).toBeGreaterThan(0);
  const sets = await calls(page, "set");
  expect(new Set(sets.map((s) => s.gesture)).size).toBe(1);
  await page.getByRole("button", { name: /^Undo/ }).click();
  await expect(properties(page).getByRole("textbox", { name: "Opacity" }).first()).toHaveValue("1");
});

test("effects on a component", async ({ page }) => {
  await open(page);
  await page.getByTestId("layer-image-0").getByRole("button").first().click();
  const effects = page.getByRole("region", { name: "Effects" });
  await expect(effects.getByRole("textbox", { name: "height" })).toBeVisible();
  await effects.getByRole("button", { name: "Add an effect" }).click();
  await page.getByRole("menuitem", { name: "Fire" }).click();
  await expect(effects.getByRole("button", { name: "Delete" })).toHaveCount(2);
  expect((await calls(page, "add_effect"))[0]).toEqual({ kind: "fire", on: { list: "image", index: 0 } });
});

test("dragging an effect moves it to another layer", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Add a component or effect" }).click();
  await page.getByRole("menuitem", { name: "Spectrum bars" }).click();
  const drag = async (from: any, to: any) => {
    const [a, b] = [(await from.boundingBox())!, (await to.boundingBox())!];
    await page.mouse.move(a.x + 60, a.y + 14);
    await page.mouse.down();
    await page.mouse.move(b.x + 60, b.y + 14, { steps: 12 });
    await expect(to).toHaveClass(/ring-accent/);
    await page.mouse.up();
  };
  // From the whole scene to the spectrum.
  await drag(page.getByTestId("layer-effect-0"), page.getByTestId("layer-waveform-0"));
  await expect.poll(async () => (await calls(page, "move_effect"))[0]).toEqual({ effect: 0, from: null, to: { list: "waveform", index: 0 } });
  await drag(page.getByTestId("layer-effect-1"), page.getByTestId("layer-scene"));
  await expect.poll(async () => (await calls(page, "move_effect"))[1]).toEqual({ effect: 1, from: { list: "image", index: 0 }, to: null });
  // The one shared by the title and the artist can be split.
  await page.getByTestId("layer-effect-2").getByRole("button").first().click();
  await page.getByRole("button", { name: "Make separate" }).click();
  await expect(page.getByTestId("layer-effect-3")).toBeVisible();
});

test("a shared effect is selected and deleted on one layer only", async ({ page }) => {
  await open(page);
  const rows = page.getByTestId("layer-effect-2").getByRole("button", { pressed: true });
  await expect(page.getByTestId("layer-effect-2")).toHaveCount(2);
  await page.getByTestId("layer-effect-2").last().getByRole("button").first().click();
  await expect(rows).toHaveCount(1);
  await expect(page.getByTestId("layer-effect-2").last().getByRole("button", { pressed: true })).toBeVisible();
  await page.keyboard.press("Delete");
  await expect(page.getByTestId("layer-effect-2")).toHaveCount(1);
  expect((await calls(page, "remove"))[0].rows).toMatchObject([{ block: { list: "effect", index: 2 }, on: { list: "text" } }]);
});

test("weather covers the scene and skips the layers switched off", async ({ page }) => {
  await open(page);
  // Not offered on a layer, only for the scene.
  await page.getByTestId("layer-image-0").hover();
  const add = page.getByRole("button", { name: "Add an effect to cover" });
  const place = await add.boundingBox();
  await add.click();
  // The row keeps its buttons in place while the menu is open.
  await page.getByRole("menuitem", { name: "Glass" }).hover();
  expect(await add.boundingBox()).toEqual(place);
  await page.screenshot({ path: `${process.env.SHOTS ?? "test-results"}/row-menu.png` });
  await expect(page.getByRole("menuitem", { name: "Glass" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Rain", exact: true })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Window rain" })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Add a component or effect" }).click();
  await page.getByRole("menuitem", { name: "Rain", exact: true }).click();
  const affected = properties(page).getByRole("group", { name: "Affected layers" });
  await expect(affected.getByRole("switch", { name: "artist" })).toBeChecked();
  await affected.getByRole("switch", { name: "artist" }).click();
  await expect(affected.getByRole("switch", { name: "artist" })).not.toBeChecked();
  expect((await calls(page, "exclude"))[0]).toMatchObject({ block: { list: "text", index: 1 }, on: true });
  await affected.getByRole("switch", { name: "artist" }).click();
  await expect(affected.getByRole("switch", { name: "artist" })).toBeChecked();
});

test("adding, reordering and hiding", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Add a component or effect" }).click();
  await page.getByRole("menuitem", { name: "Polygon" }).click();
  await expect(properties(page).getByRole("textbox", { name: "Sides" })).toBeVisible();
  await page.getByTestId("layer-text-1").hover();
  await page.getByRole("button", { name: "Hide artist" }).click();
  await expect(page.getByRole("button", { name: "Show artist" })).toBeVisible();
  const from = (await page.getByTestId("layer-text-1").boundingBox())!;
  const to = (await page.getByTestId("layer-text-0").boundingBox())!;
  await page.mouse.move(from.x + 60, from.y + 14);
  await page.mouse.down();
  await page.mouse.move(to.x + 60, to.y + 20, { steps: 12 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "reorder"))[0]).toEqual({ blocks: [{ list: "text", index: 1 }], to: { list: "text", index: 0 } });
  // A shape can go above a text: layers of every kind share one order.
  const shape = (await page.getByTestId("layer-shape-0").boundingBox())!;
  const text = (await page.getByTestId("layer-text-1").boundingBox())!;
  await page.mouse.move(shape.x + 60, shape.y + 14);
  await page.mouse.down();
  await page.mouse.move(text.x + 60, text.y + 14, { steps: 12 });
  await page.mouse.up();
  await expect.poll(async () => (await calls(page, "reorder"))[1]?.blocks).toEqual([{ list: "shape", index: 0 }]);
  expect((await calls(page, "reorder"))[1].to.list).toBe("text");
});

test("code: apply, errors and drafts", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Edit", exact: true }).first().click();
  const code = page.getByRole("region", { name: "Background" });
  const editor = code.getByRole("textbox");
  await expect(editor).toContainText("fn visualize");
  await editor.press("ControlOrMeta+a");
  await page.keyboard.type("// one\nBROKEN");
  await expect(code.getByText("Not applied yet")).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(code.getByRole("alert")).toContainText("Line 2");
  await expect(code.locator(".cm-lint-marker-error")).toHaveCount(1);
  await page.screenshot({ path: `${process.env.SHOTS ?? "test-results"}/code-error.png` });
  await code.getByRole("button", { name: "Close code" }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).first().click();
  await expect(editor).toContainText("BROKEN");
  await code.getByRole("button", { name: "Discard" }).click();
  await expect(editor).toContainText("fn visualize");
});

test("saving, messages and the last good picture", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: /^Save/ }).click();
  await expect(page.getByRole("status").getByText("Saved")).toBeVisible();
  await page.evaluate(() => (window as any).emitEvent("engine", { type: "problem", message: "missing.png: not found" }));
  await expect(page.getByText("This is the last picture that worked.")).toBeVisible();
  await page.evaluate(() => (window as any).emitEvent("engine", { type: "problem", message: null }));
  await expect(page.getByText("This is the last picture that worked.")).toHaveCount(0);
});

test("the preview keeps its shape", async ({ page }) => {
  await open(page);
  const ratio = async () => {
    const r = (await calls(page, "place_canvas")).at(-1)!.rect;
    return r.width / r.height;
  };
  await expect.poll(ratio).toBeCloseTo(16 / 9, 1);
  await page.getByRole("button", { name: /^Shape of the preview/ }).click();
  await page.getByRole("menuitem", { name: "9:16" }).click();
  await expect.poll(ratio).toBeCloseTo(9 / 16, 1);
});

for (const [width, height] of [[1280, 800], [1920, 1080]]) {
  test(`pictures of every panel at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await open(page);
    const shot = (name: string) => page.screenshot({ path: `${process.env.SHOTS ?? "test-results"}/${width}-${name}.png` });
    const fits = async (name: string) => {
      const wide = await page.evaluate(() => [...document.querySelectorAll("aside, nav, header, footer")].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.tagName + e.getAttribute("aria-label")));
      expect(wide, name).toEqual([]);
    };
    await shot("scene");
    await page.getByTestId("layer-image-0").getByRole("button").first().click();
    await page.getByRole("button", { name: "Use a formula for size" }).click();
    await shot("image");
    await fits("image");
    await page.getByTestId("layer-text-0").getByRole("button").first().click();
    await shot("text");
    await page.getByTestId("layer-effect-0").getByRole("button").first().click();
    await shot("effect");
    for (const kind of ["Polygon", "Wave circle", "Particles"]) {
      await page.getByRole("button", { name: "Add a component or effect" }).click();
      if (kind === "Polygon") await shot("menu");
      await page.getByRole("menuitem", { name: kind }).click();
      await expect(page.getByTestId("selection")).toBeVisible();
      await shot(kind.toLowerCase().replace(" ", "-"));
      await fits(kind);
    }
    await page.keyboard.press("Escape");
    await page.getByRole("switch", { name: "Post-processing" }).click();
    await expect(properties(page).getByRole("heading", { name: "Post-processing" })).toBeVisible();
    await shot("post");
    await page.getByRole("button", { name: "Script" }).click();
    await shot("script");
    await page.evaluate(() => (window as any).emitEvent("engine", { type: "song", title: "Marele Premiu al României", artist: "BelutAI", duration: 185, position: 72, playing: true, open: true }));
    await page.evaluate(() => (window as any).emitEvent("menu", "unknown"));
    await fits("song");
    await shot("song");
  });
}
