import type { Page } from "@playwright/test";

export type Label = "preview" | "main" | "stack";

/**
 * Runs in the page, before Magpie: a small history that answers the commands
 * the interface sends, and remembers them in `window.calls`.
 */
function install({ label, start }: { label: Label; start: Record<string, unknown> }) {
  const w = window as any;
  const now = Date.now();
  const minute = 60_000;
  const item = (id: string, kind: string, preview: string, app: string, ago: number, more = {}) => ({
    id, kind, preview, name: null, flavor: null, imagePath: null, fileNames: [], fileCount: 0, sourceApp: app, processing: false, expiresAt: null,
    pinned: false, createdAt: now, lastCopiedAt: now - ago * minute, ...more,
  });
  let items: any[] = [
    item("1", "text", "The quarterly numbers are in, so let us move the review to Thursday.", "Mail", 0),
    item("2", "image", "Image, 512 × 512", "Safari", 3, { imagePath: "/picture.png" }),
    item("3", "files", "report.pdf and 2 more files", "Finder", 12, {
      fileNames: ["report.pdf", "photo.jpg", "notes.txt"], fileCount: 3, pinned: true,
    }),
    item("4", "html", "Release notes Faster search", "Notes", 70),
    item("5", "text", "https://www.example.com/a/long/path?with=query", "Safari", 3000, { flavor: "link", pinned: true }),
    item("6", "text", "#F5B942", "Figma", 4000, { flavor: "color" }),
    item("7", "text", "Café review", "Slack", 90000),
  ];
  const settings: Record<string, unknown> = {
    shortcut: "CmdOrCtrl+Shift+V", shortcutLabel: "⌘ ⇧ V", shortcutMenuLabel: "⇧⌘V", shortcutProblem: null,
    launchAtLogin: false, plainText: false, animations: false, paused: false, copySound: "Chirp",
    pasteSound: "Chirp", stackShortcut: "CmdOrCtrl+Shift+C", stackShortcutLabel: "⌘ ⇧ C",
    stackShortcutMenuLabel: "⇧⌘C", stackShortcutProblem: null, offersStack: true, volume: 60, maxAgeDays: 90, maxItems: 5000, ignoredApps: ["Bank"], secrets: "after1Min", ...start,
  };
  let lists = [
    { id: "r", name: "Replies", items: ["1", "7"] },
    { id: "a", name: "Addresses", items: ["7"] },
  ];
  /** The Paste Stack; tests change it through `window.stack`. */
  const stack = { entries: [] as { label: string; state: string }[], lastFirst: false, trusted: true, paused: false };
  w.stack = stack;
  w.missing = {};
  /** The addresses of videos, by "item/index". */
  w.videos = {};
  const trash: any[][] = [];
  const callbacks: Record<number, (event: unknown) => void> = {};
  const listeners: Record<string, Set<number>> = {};
  let nextId = 0;
  w.calls = [];
  w.settings = settings;
  w.setProcessing = (id: string, processing: boolean) => {
    items = items.map((i) => (i.id === id ? { ...i, processing } : i));
    w.fire("history-changed");
  };
  w.setExpiry = (id: string, expiresAt: number | null) => {
    items = items.map((i) => (i.id === id ? { ...i, expiresAt } : i));
    w.fire("history-changed");
  };
  w.fire = (event: string, payload?: unknown) =>
    listeners[event]?.forEach((id) => callbacks[id]({ event, id, payload }));
  const ofType = (type: string, i: any) =>
    type === "text" ? ["text", "html"].includes(i.kind) && !i.flavor
      : type === "file" ? i.kind === "files"
      : i.kind === type || i.flavor === type;

  const commands: Record<string, (a: any) => unknown> = {
    "plugin:event|listen": (a) => ((listeners[a.event] ??= new Set()).add(a.handler), a.handler),
    "plugin:event|unlisten": (a) => void listeners[a.event]?.delete(a.eventId),
    "plugin:app|name": () => "Magpie",
    startup_error: () => null,
    search: ({ query, filter: f }) =>
      items.filter((i) =>
        (!f.pinnedOnly || i.pinned) && (!f.list || lists.find((l) => l.id === f.list)?.items.includes(i.id)) &&
        (!f.type || ofType(f.type, i)) && (!f.app || i.sourceApp === f.app) &&
        (!f.since || i.lastCopiedAt >= f.since) && i.preview.toLowerCase().includes(query.toLowerCase())),
    source_apps: () => [...new Set(items.map((i) => i.sourceApp))].sort(),
    item_html: () =>
      "<h1 onclick='x'>Release notes</h1><script>window.pwned=1</script><b>Faster</b> search<img src=x onerror='window.pwned=2'>",
    item_text: (a) => `${items.find((i) => i.id === a.id).preview}\n\nThe second paragraph.`,
    file_thumbnail: (a) => (w.missing[a.id] ? { url: "/picture.png", isIcon: false, missing: w.missing[a.id] } : null),
    file_video: ({ id, index }) => w.videos[`${id}/${index}`] ?? null,
    lists: () => lists.map(({ id, name }) => ({ id, name })),
    create_list: ({ name, ids }) => {
      if (lists.some((l) => l.name === name)) throw "You already have a list with this name.";
      lists = [...lists, { id: `new-${name}`, name, items: ids }];
      w.fire("history-changed");
      return { id: `new-${name}`, name };
    },
    rename_list: ({ id, name }) => {
      lists = lists.map((l) => (l.id === id ? { ...l, name } : l));
      w.fire("history-changed");
    },
    delete_list: ({ id }) => {
      lists = lists.filter((l) => l.id !== id);
      w.fire("history-changed");
    },
    lists_with: ({ ids }) => lists.filter((l) => ids.every((id: string) => l.items.includes(id))).map((l) => l.id),
    set_in_list: ({ list, ids, included }) => {
      const l = lists.find((one) => one.id === list)!;
      l.items = l.items.filter((id) => !ids.includes(id)).concat(included ? ids : []);
      w.fire("history-changed");
    },
    edit_item: ({ id, name, text, asNew }) => {
      const old = items.find((i) => i.id === id);
      const changed = { ...old, name: name || null, preview: text ?? old.preview, id: asNew ? "new" : id };
      items = asNew ? [changed, ...items] : items.map((i) => (i.id === id ? changed : i));
      w.fire("history-changed");
      return changed.id;
    },
    stack: () => ({ ...stack, entries: [...stack.entries] }),
    paste_rest_of_stack: () => ({ outcome: "pasted" }),
    get_settings: () => ({ ...settings }),
    update_settings: ({ patch }) => (Object.assign(settings, patch), w.fire("settings-changed"), { ...settings }),
    accessibility_status: () => ({ applies: true, trusted: true, asked: true }),
    paste_items: () => ({ outcome: "pasted" }),
    delete_items: ({ ids }) => {
      trash.push(items);
      items = items.filter((i) => !ids.includes(i.id));
      w.fire("history-changed");
      return ids.length;
    },
    undo_delete: () => {
      const before = trash.pop() ?? items;
      const back = before.filter((i) => !items.includes(i)).map((i) => i.id);
      items = before;
      w.fire("history-changed");
      return back;
    },
    clear_history: () => {
      const count = items.filter((i) => !i.pinned).length;
      items = items.filter((i) => i.pinned);
      w.fire("history-changed");
      return count;
    },
  };
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  w.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label }, currentWebview: { label, windowLabel: label } },
    transformCallback: (callback: any) => ((callbacks[++nextId] = callback), nextId),
    unregisterCallback() {},
    convertFileSrc: (path: string) => path,
    async invoke(command: string, args: unknown) {
      w.calls.push([command, args]);
      return commands[command]?.(args);
    },
  };
}

const SIZES = {
  preview: { width: 1240, height: 196 },
  main: { width: 380, height: 600 },
  stack: { width: 300, height: 340 },
};

/** One of Magpie's windows, at its real size. */
export async function open(page: Page, label: Label, start: Record<string, unknown> = {}) {
  await page.setViewportSize(SIZES[label]);
  await page.route("**/picture.png", (route) => route.fulfill({ path: "tests/ui/picture.png" }));
  await page.route("**/clip.mp4", (route) => route.fulfill({ path: "tests/ui/clip.mp4" }));
  await page.addInitScript(install, { label, start });
  await page.goto("/");
  await page.locator(label === "stack" ? ".stack-window" : "[role=option]").first().waitFor();
}

/** The arguments of every call of a command. */
export function calls(page: Page, command: string): Promise<any[]> {
  return page.evaluate((c) => (window as any).calls.filter((x: any) => x[0] === c).map((x: any) => x[1]), command);
}

export function fire(page: Page, event: string, payload?: unknown): Promise<void> {
  return page.evaluate(([e, p]) => (window as any).fire(e, p), [event, payload] as const);
}

/** The ids of the selected items. */
export function selected(page: Page): Promise<string[]> {
  return page.locator("[role=option][aria-selected=true]").evaluateAll((all) => all.map((el) => el.id.slice(5)));
}

export async function press(page: Page, ...keys: string[]) {
  for (const key of keys) await page.keyboard.press(key);
}
