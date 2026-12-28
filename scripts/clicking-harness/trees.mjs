// Reads the pages of pages.mjs the way a program tells them (names, kinds, states, places, colours) and writes one file
// a page, in the form of `control_tree::Raw`. Chromium's own accessibility tree, the one Edge gives to Windows.
//
//   node trees.mjs <folder with pages> <folder for trees>
import { mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT ?? "playwright");

const KIND = { button: "Button", link: "Hyperlink", textbox: "Edit", searchbox: "Edit", checkbox: "CheckBox", radio: "RadioButton", combobox: "ComboBox", listbox: "List", option: "ListItem", tab: "TabItem", tablist: "Tab", menuitem: "MenuItem", menu: "Menu", menubar: "MenuBar", toolbar: "ToolBar", table: "Table", grid: "DataGrid", row: "DataItem", cell: "DataItem", gridcell: "DataItem", columnheader: "HeaderItem", rowheader: "HeaderItem", list: "List", listitem: "ListItem", heading: "Text", StaticText: "Text", image: "Image", img: "Image", slider: "Slider", spinbutton: "Spinner", switch: "Button", dialog: "Window", article: "Group", navigation: "Group", main: "Group", complementary: "Group", region: "Group", group: "Group", banner: "Group", contentinfo: "Group", form: "Group", RootWebArea: "Document", Date: "Custom", MenuListPopup: "List" };
const [, , from, to] = process.argv;
mkdirSync(to, { recursive: true });
const browser = await chromium.launch();
for (const size of [[1180, 700]]) {
  const page = await browser.newPage({ viewport: { width: size[0], height: size[1] } });
  const cdp = await page.context().newCDPSession(page);
  for (const f of readdirSync(from).filter((f) => f.endsWith(".html"))) {
    await page.goto(`file://${resolve(from, f)}`);
    const { nodes } = await cdp.send("Accessibility.getFullAXTree");
    const byId = new Map(nodes.map((n) => [n.nodeId, n]));
    const raw = [{ parent: null, kind: "Window", name: `${f.replace(".html", "")} - Edge`, x: 0, y: 0, w: size[0], h: size[1] + 80, window: 1 }];
    for (const [i, name] of ["Minimize", "Restore", "Close"].entries()) raw.push({ parent: 0, kind: "Button", name, x: size[0] - 138 + i * 46, y: 0, w: 46, h: 36, invoke: true });
    raw.push({ parent: 0, kind: "ToolBar", name: "App bar", x: 0, y: 36, w: size[0], h: 44 });
    const bar = raw.length - 1;
    for (const [i, name] of ["Back", "Refresh", "Address and search bar", "Settings and more (Alt+F)"].entries()) raw.push({ parent: bar, kind: i === 2 ? "Edit" : "Button", name, x: [4, 44, 100, size[0] - 50][i], y: 40, w: i === 2 ? 760 : 36, h: 34, invoke: i !== 2 });
    const boxes = new Map();
    const boxOf = async (id) => {
      if (!id) return null;
      if (!boxes.has(id)) boxes.set(id, await cdp.send("DOM.getBoxModel", { backendNodeId: id }).then((b) => { const q = b.model.border; const xs = [q[0], q[2], q[4], q[6]], ys = [q[1], q[3], q[5], q[7]]; return { x: Math.round(Math.min(...xs)), y: Math.round(Math.min(...ys)) + 80, w: Math.round(Math.max(...xs) - Math.min(...xs)), h: Math.round(Math.max(...ys) - Math.min(...ys)) }; }, () => null));
      return boxes.get(id);
    };
    const add = async (n, parent, around) => {
      const role = n.role?.value;
      const prop = (k) => n.properties?.find((p) => p.name === k)?.value?.value;
      let me = parent;
      const box = (await boxOf(n.backendDOMNodeId)) ?? around;
      if (!n.ignored && KIND[role] && !(role === "StaticText" && !n.name?.value?.trim())) {
        const checked = prop("checked") ?? prop("pressed");
        const seen = box.y < size[1] + 80 && box.y + box.h > 80;
        const clip = role === "RootWebArea" ? { x: 0, y: 80, w: size[0], h: size[1] } : box;
        const r = { parent, kind: KIND[role], name: n.name?.value ?? "", ...clip };
        if (n.description?.value) r.help = n.description.value;
        if (role === "switch") r.word = "toggle switch";
        if (["article", "row", "dialog"].includes(role)) r.word = role;
        if (n.value?.value !== undefined && role !== "StaticText") r.value = String(n.value.value);
        if (role === "textbox" || role === "searchbox") r.read_only = false;
        if (prop("disabled")) r.disabled = true;
        if (!seen || prop("hidden")) r.hidden = true;
        if (prop("focusable")) r.focusable = true;
        if (checked !== undefined && role !== "radio") r.on = String(checked) === "true";
        if (role === "radio" || role === "tab" || role === "option") r.selected = String(checked ?? prop("selected")) === "true";
        if (prop("expanded") !== undefined) r.expanded = prop("expanded");
        if (role === "combobox") r.expanded = false;
        if (["button", "link", "menuitem", "switch"].includes(role)) r.invoke = true;
        if (role === "heading") r.heading = prop("level") ?? 2;
        if (role === "dialog") { r.dialog = true; r.modal = !!prop("modal"); }
        const type = role === "textbox" && n.backendDOMNodeId ? await cdp.send("DOM.describeNode", { backendNodeId: n.backendDOMNodeId }).then((d) => d.node.attributes?.join(" ") ?? "") : "";
        if (/type password/.test(type)) { r.password = true; delete r.value; }
        raw.push(r);
        me = raw.length - 1;
      }
      for (const c of n.childIds ?? []) if (byId.has(c)) await add(byId.get(c), me, box);
    };
    raw.push();
    await add(nodes.find((n) => !n.parentId), 0, { x: 0, y: 80, w: size[0], h: size[1] });
    writeFileSync(join(to, f.replace(".html", ".json")), JSON.stringify({ name: f.replace(".html", ""), window: { x: 0, y: 0, w: size[0], h: size[1] + 80 }, raw }));
  }
}
await browser.close();
