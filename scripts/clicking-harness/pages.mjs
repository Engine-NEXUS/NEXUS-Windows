// Web pages like the ones people use (mail, meetings, social media, shops, forms, editors, dashboards), for the
// simulation and for real clicks in Edge. All names in them are made up.
//
//   node pages.mjs <folder> [variants]     writes <folder>/<kind>-<n>.html
//
// Every control tells the page's own server when it was used, so a test knows what was really pressed.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

function rng(seed) {
  let s = (seed * 2654435761) >>> 0 || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}
const PEOPLE = ["Anna", "Ben", "Carla", "David", "Elena", "Farid", "Grace", "Hugo", "Ines", "Jonas", "Kavya", "Liam", "Meera", "Noah", "Olga", "Pavel", "Quinn", "Rosa", "Samir", "Tara"];
const LAST = ["Weber", "Novak", "Rossi", "Khan", "Silva", "Mehta", "Larsen", "Dubois", "Okoye", "Tanaka"];
const THINGS = ["Budget 2027", "Travel plan", "Meeting notes", "Invoice 4411", "Photos from Sunday", "Team lunch", "Website draft", "Project Alpha", "New contract", "Weekly report", "Holiday list", "Shopping list", "Security update", "Release checklist", "Course material", "Rent statement"];
const GOODS = ["Desk lamp", "Water bottle", "Running shoes", "Wireless mouse", "Coffee grinder", "Backpack", "Desk chair", "Notebook set", "Rain jacket", "Phone case", "Garden hose", "Frying pan"];
const COLORS = { red: "#d32f2f", green: "#2e8b3d", blue: "#1a66d6", yellow: "#f2c200", orange: "#ef7a1a", purple: "#7b3fc4", pink: "#f58ab8", gray: "#8a8a8a", black: "#111111", white: "#ffffff" };

class Page {
  constructor(seed) { this.r = rng(seed); this.n = 0; this.seed = seed; }
  pick(a) { return a[Math.floor(this.r() * a.length)]; }
  some(a, n) { const b = [...a]; const out = []; while (out.length < n && b.length) out.push(b.splice(Math.floor(this.r() * b.length), 1)[0]); return out; }
  chance(p) { return this.r() < p; }
  key() { return `k${++this.n}`; }
  who() { return `${this.pick(PEOPLE)} ${this.pick(LAST)}`; }
  btn(label, o = {}) {
    const c = o.color ? ` style="background:${COLORS[o.color]};color:${["yellow", "white", "pink"].includes(o.color) ? "#111" : "#fff"}"` : "";
    return `<button data-k="${this.key()}"${o.aria ? ` aria-label="${o.aria}"` : ""}${o.off ? " disabled" : ""}${o.title ? ` title="${o.title}"` : ""}${o.press !== undefined ? ` aria-pressed="${o.press}"` : ""}${o.pop ? ` aria-haspopup="menu" aria-expanded="false"` : ""}${c}>${label}</button>`;
  }
  icon(sign, name, o = {}) { return this.btn(sign, { ...o, aria: o.title ? undefined : name, title: o.title }); }
  link(label, o = {}) { return `<a href="#${this.key()}" data-k="k${this.n}"${o.aria ? ` aria-label="${o.aria}"` : ""}>${label}</a>`; }
  field(label, o = {}) {
    const k = this.key(), type = o.type ?? "text";
    const box = o.area ? `<textarea id="${k}" data-k="${k}" rows="3" placeholder="${o.hint ?? ""}"></textarea>` : `<input id="${k}" data-k="${k}" type="${type}" placeholder="${o.hint ?? ""}" value="${o.value ?? ""}">`;
    if (o.how === "aria") return box.replace("<input", `<input aria-label="${label}"`).replace("<textarea", `<textarea aria-label="${label}"`);
    if (o.how === "beside") return `<span class="f"><span>${label}</span> ${box}</span>`;
    if (o.how === "hint") return box.replace(/placeholder="[^"]*"/, `placeholder="${label}"`);
    return `<span class="f"><label for="${k}">${label}</label> ${box}</span>`;
  }
  check(label, o = {}) {
    const k = this.key(), on = o.on ? " checked" : "";
    if (o.how === "beside") return `<span class="c"><input id="${k}" data-k="${k}" type="checkbox"${on}> <span>${label}</span></span>`;
    return `<label class="c"><input id="${k}" data-k="${k}" type="${o.type ?? "checkbox"}"${o.name ? ` name="${o.name}"` : ""}${on}> ${label}</label>`;
  }
  toggle(label, on = this.chance(0.5)) { return `<div class="row sw"><span id="t${++this.n}">${label}</span><button role="switch" class="switch" data-k="k${this.n}" aria-checked="${on}" aria-labelledby="t${this.n}"></button></div>`; }
  select(label, options, o = {}) {
    const k = this.key();
    const box = `<select id="${k}" data-k="${k}"${o.how === "aria" ? ` aria-label="${label}"` : ""}>${options.map((x) => `<option>${x}</option>`).join("")}</select>`;
    if (o.how === "aria") return box;
    if (o.how === "beside") return `<span class="f"><span>${label}</span> ${box}</span>`;
    return `<span class="f"><label for="${k}">${label}</label> ${box}</span>`;
  }
  slider(label, v = 40) { const k = this.key(); return `<span class="f"><label for="${k}">${label}</label> <input type="range" id="${k}" data-k="${k}" min="0" max="100" value="${v}"></span>`; }
  tabs(names, on = 0) { return `<div role="tablist" class="tabs">${names.map((t, i) => `<div role="tab" tabindex="0" data-k="${this.key()}" aria-selected="${i === on}">${t}</div>`).join("")}</div>`; }
  bar(name, items) { return `<div role="toolbar" aria-label="${name}" class="bar">${items.join(" ")}</div>`; }
  nav(items, name = "Main") { return `<nav aria-label="${name}">${items.map((i) => this.link(i)).join("")}</nav>`; }
}

const kinds = {
  mail(p) {
    const rows = Array.from({ length: 7 + Math.floor(p.r() * 5) }, () => { const w = p.who(), t = p.pick(THINGS); return `<li class="line">${p.check("", {}).replace('type="checkbox"', `type="checkbox" aria-label="Select ${w}"`)} ${p.icon("☆", "Star")} ${p.link(`<b>${w}</b> ${t}`)} <span class="time">${1 + Math.floor(p.r() * 12)}:${10 + Math.floor(p.r() * 49)}</span> ${p.icon("🗑", "Delete")}</li>`; });
    return p.bar("Mail", [p.btn("New mail", { color: "blue" }), p.btn("Delete", { off: p.chance(0.4) }), p.btn("Archive"), p.btn("Move to", { pop: true }), p.btn("Mark as read"), p.icon("⟳", "Refresh"), p.field("Search mail", { how: "aria", hint: "Search mail" })]) +
      `<div class="cols">${p.nav(["Inbox 12", "Drafts 3", "Sent", "Junk", "Archive folder", "Deleted items"], "Folders")}<main><h2>Inbox</h2><ul>${rows.join("")}</ul></main></div>`;
  },
  mailopen(p) {
    const who = p.some(PEOPLE, 3);
    return p.bar("Message", [p.btn("Back"), p.btn("Archive"), p.btn("Delete"), p.icon("⋮", "More")]) + `<main><h1>${p.pick(THINGS)}</h1>` +
      who.map((w) => `<article aria-label="Message from ${w}"><h3>${w} ${p.pick(LAST)}</h3><p>Hello, here is what we talked about last week. Please have a look.</p>${p.btn("Reply")} ${p.btn("Reply all")} ${p.btn("Forward")} ${p.icon("☆", "Star")}</article>`).join("") +
      `${p.field("Write a reply", { how: "hint", area: true })} ${p.btn("Send", { color: "blue" })} ${p.btn("Discard")}</main>`;
  },
  compose(p) {
    return `<main role="dialog" aria-label="New message"><h2>New message</h2>${p.field("To", { how: "beside" })}${p.field("Cc", { how: "beside" })}${p.field("Subject", { how: "hint" })}` +
      p.bar("Formatting", [p.icon("B", "Bold", { press: false }), p.icon("I", "Italic", { press: true }), p.icon("U", "Underline", { press: false }), p.select("Font", ["Arial", "Calibri", "Georgia"], { how: "aria" }), p.select("Font size", ["10", "11", "12", "14"], { how: "aria" }), p.icon("A", "Text colour"), p.icon("🔗", "Insert link"), p.icon("📎", "Attach file")]) +
      `${p.field("Message", { how: "aria", area: true })}<div>${p.btn("Send", { color: "blue" })} ${p.btn("Save draft")} ${p.btn("Discard", { color: p.pick(["red", "gray"]) })}</div></main>`;
  },
  meeting(p) {
    const who = p.some(PEOPLE, 4);
    return `<header><h2>${p.pick(["Weekly sync", "Design review", "Standup"])}</h2><span>00:12:44</span></header><div class="tiles">${who.map((w) => `<div class="tile"><span>${w}</span>${p.icon("📌", `Pin ${w}`)}${p.icon("🔇", `Mute ${w}`)}</div>`).join("")}</div>` +
      p.bar("Call", [p.icon("🎤", "Mute microphone", { press: true }), p.icon("📷", "Turn off camera"), p.icon("🖥", "Share screen"), p.icon("✋", "Raise hand"), p.icon("💬", "Chat"), p.icon("👥", "Participants"), p.icon("⋯", "More actions", { pop: true }), p.btn("Leave", { color: "red" })]) +
      `<aside aria-label="Chat"><h3>Chat</h3>${who.map((w) => `<p><b>${w}</b> See you there</p>`).join("")}${p.field("Type a message", { how: "hint" })}${p.btn("Send")}</aside>`;
  },
  join(p) {
    return `<main><h1>Join a meeting</h1>${p.field("Meeting code")}${p.field("Your name", { value: "Guest" })}${p.toggle("Microphone")}${p.toggle("Camera")}${p.select("Speaker", ["Headset", "Laptop speakers"])}${p.btn("Join now", { color: "green" })} ${p.btn("Cancel")} ${p.link("Test your sound")}</main>`;
  },
  feed(p) {
    const posts = Array.from({ length: 4 }, () => { const w = p.who(); return `<article aria-label="Post by ${w}"><h3>${w}</h3><p>${p.pick(["What a morning by the lake.", "Our new shop opens on Friday.", "Does anyone know a good plumber?", "Finished my first half marathon."])}</p>${p.btn(`${Math.floor(p.r() * 90)} likes`)} ${p.btn("Like")} ${p.btn("Comment")} ${p.btn("Share")} ${p.btn("Save")} ${p.icon("⋯", "More options", { pop: true })}</article>`; });
    return `<header>${p.link("Home")}${p.field("Search people", { how: "aria" })}${p.icon("🔔", "Notifications 4")}${p.icon("✉", "Messages")}${p.icon("●", "Your profile")}</header><div class="cols">${p.nav(["Friends", "Groups", "Marketplace", "Events", "Saved"])}<main>${p.field("What is on your mind?", { how: "hint" })}${p.btn("Post", { color: "blue" })}${posts.join("")}</main></div>`;
  },
  profile(p) {
    const w = p.who();
    return `<main><h1>${w}</h1><p>${Math.floor(p.r() * 900)} followers</p>${p.btn("Follow", { color: "blue" })} ${p.btn("Message")} ${p.icon("⋯", "More")}${p.tabs(["Posts", "Photos", "Videos", "About"])}<div class="grid">${Array.from({ length: 8 }, (_, i) => `<a href="#p" data-k="${p.key()}" aria-label="Photo ${i + 1}"><div class="pic" style="background:${COLORS[p.pick(Object.keys(COLORS))]}"></div></a>`).join("")}</div></main>`;
  },
  chat(p) {
    const who = p.some(PEOPLE, 8), open = who[0];
    return `<div class="cols"><section aria-label="Chats"><h2>Chats</h2>${p.field("Search or start a chat", { how: "hint" })}<ul>${who.map((w) => `<li class="line" tabindex="0" data-k="${p.key()}"><b>${w}</b> <span>${p.pick(["See you", "Thanks", "On my way", "Call me later"])}</span></li>`).join("")}</ul></section><main><header><b>${open}</b> ${p.icon("📞", "Voice call")} ${p.icon("🎥", "Video call")} ${p.icon("🔍", "Search in chat")} ${p.icon("⋮", "Menu", { pop: true })}</header>${Array.from({ length: 4 }, () => `<p class="bubble">${p.pick(["Are you coming tonight?", "I sent you the file.", "Yes, at eight.", "Great"])}</p>`).join("")}<footer>${p.icon("😊", "Emoji")} ${p.icon("📎", "Attach")} ${p.field("Type a message", { how: "hint" })} ${p.icon("➤", "Send")}</footer></main></div>`;
  },
  shop(p) {
    return `<header>${p.link("Home")}${p.field("Search products", { how: "aria" })}${p.btn("Search")}${p.icon("🛒", "Cart 2 items")}${p.link("Sign in")}</header><div class="cols"><aside aria-label="Filters"><h3>Price</h3>${p.check("Under 25")}${p.check("25 to 50")}${p.check("Over 50")}<h3>Colour</h3>${p.check("Black")}${p.check("Blue")}${p.check("Red")}<h3>Rating</h3>${p.check("4 stars and up", { how: "beside" })}</aside><main>${p.select("Sort by", ["Best match", "Price: low to high", "Price: high to low", "Newest"])}<div class="grid">${p.some(GOODS, 9).map((g) => `<div class="card"><a href="#g" data-k="${p.key()}" aria-label="${g}"><div class="pic"></div></a>${p.link(g)}<span>${5 + Math.floor(p.r() * 90)}.99</span>${p.btn("Add to cart", { color: "yellow" })} ${p.icon("♡", "Add to wish list")}</div>`).join("")}</div></main></div>`;
  },
  product(p) {
    const g = p.pick(GOODS);
    return `<main><nav aria-label="Breadcrumb">${p.link("Home")} ${p.link("Household")}</nav><h1>${g}</h1><div class="pic big"></div><span>29.99</span><fieldset><legend>Size</legend>${["S", "M", "L", "XL"].map((s) => p.check(s, { type: "radio", name: "s" })).join("")}</fieldset><fieldset><legend>Colour</legend>${["Red", "Green", "Blue"].map((c) => p.btn(" ", { color: c.toLowerCase(), aria: c })).join(" ")}</fieldset>${p.select("Quantity", ["1", "2", "3", "4"])}${p.btn("Add to cart", { color: "yellow" })} ${p.btn("Buy now", { color: "orange" })} ${p.link("Add to wish list")}${p.tabs(["Description", "Reviews", "Shipping"])}${p.some(PEOPLE, 3).map((w) => `<article aria-label="Review by ${w}"><h4>${w}</h4><p>Good quality.</p>${p.btn("Helpful")} ${p.btn("Report")}</article>`).join("")}</main>`;
  },
  cart(p) {
    return `<main><h1>Your cart</h1><table><thead><tr><th>Product</th><th>Quantity</th><th>Price</th><th></th></tr></thead><tbody>${p.some(GOODS, 4).map((g) => `<tr><td>${p.link(g)}</td><td>${p.icon("−", "Decrease")} <span>1</span> ${p.icon("+", "Increase")}</td><td>19.99</td><td>${p.btn("Remove")} ${p.btn("Save for later")}</td></tr>`).join("")}</tbody></table>${p.field("Voucher code")}${p.btn("Apply")}<div>${p.btn("Continue shopping")} ${p.btn("Checkout", { color: "green" })}</div></main>`;
  },
  checkout(p) {
    return `<main><h1>Delivery</h1><form onsubmit="return false"><h2>Address</h2>${p.field("First name")}${p.field("Last name")}${p.field("Street")}${p.field("City", { how: "beside" })}${p.field("Postcode", { how: "beside" })}${p.select("Country", ["Austria", "France", "Germany", "India", "Italy"])}<h2>Delivery option</h2>${["Standard", "Express", "Pick up"].map((s) => p.check(s, { type: "radio", name: "d" })).join("")}<h2>Payment</h2>${["Card", "Invoice"].map((s) => p.check(s, { type: "radio", name: "pay" })).join("")}${p.check("Same billing address", { on: true })}${p.check("I accept the terms", {})}${p.btn("Back")} ${p.btn("Place order", { color: "green" })}</form></main>`;
  },
  form(p) {
    const how = p.pick([undefined, "beside", undefined]);
    return `<main><h1>${p.pick(["Register", "Course application", "Contact us"])}</h1>${p.field("Full name", { how })}${p.field("Email address", { how, type: "email" })}${p.field("Phone number", { how, type: "tel" })}${p.field("Date of birth", { type: "date" })}${p.select("Department", ["Sales", "Support", "Research"], { how })}${p.select("Language", ["English", "German", "Hindi", "Spanish"], { how })}<fieldset><legend>Contact by</legend>${["Email", "Phone", "Post"].map((s) => p.check(s, { type: "radio", name: "c" })).join("")}</fieldset>${p.field("Comments", { area: true })}${p.check("Send me the newsletter")}${p.check("I agree to the rules", { how: "beside" })}${p.slider("How satisfied are you")}<div>${p.btn("Submit", { color: p.pick(["blue", "green"]) })} ${p.btn("Reset")} ${p.btn("Cancel")}</div></main>`;
  },
  login(p) {
    return `<main><h1>Welcome back</h1>${p.field("Email or phone")}${p.field("Password", { type: "password" })}${p.check("Remember me")}${p.link("Forgot your password?")}${p.btn("Sign in", { color: "blue" })}<p>or</p>${p.btn("Continue with Google")} ${p.btn("Continue with Apple")} ${p.link("Create an account")}</main>`;
  },
  settings(p) {
    return `<div class="cols">${p.nav(["General", "Account", "Privacy", "Notifications", "Appearance", "Language", "About"], "Settings")}<main><h1>Settings</h1><h2>Notifications</h2>${p.toggle("Email notifications")}${p.toggle("Desktop notifications")}${p.toggle("Sound")}<h2>Appearance</h2>${p.select("Theme", ["Light", "Dark", "System"])}${p.slider("Text size")}${p.toggle("Compact view")}<h2>Privacy</h2>${p.toggle("Share usage data")}${p.toggle("Personalised ads")}${p.btn("Clear history")} ${p.btn("Download my data")}<h2>Account</h2>${p.btn("Change password")} ${p.btn("Sign out")} ${p.btn("Delete account", { color: "red" })}</main></div>`;
  },
  editor(p) {
    return `<div role="menubar" aria-label="Menu" class="bar">${["File", "Edit", "View", "Insert", "Format", "Tools", "Help"].map((m) => `<span role="menuitem" tabindex="0" aria-haspopup="true" data-k="${p.key()}">${m}</span>`).join("")}</div>` +
      p.bar("Tools", [p.icon("↶", "Undo"), p.icon("↷", "Redo", { off: true }), p.icon("🖨", "Print"), p.select("Zoom", ["50%", "75%", "100%", "125%"], { how: "aria" }), p.select("Style", ["Normal text", "Title", "Heading 1", "Heading 2"], { how: "aria" }), p.select("Font", ["Arial", "Calibri", "Verdana"], { how: "aria" }), p.icon("−", "Decrease font size"), p.field("Font size", { how: "aria", value: "11" }), p.icon("+", "Increase font size"), p.icon("B", "Bold", { press: false }), p.icon("I", "Italic", { press: false }), p.icon("U", "Underline", { press: false }), p.icon("A", "Text colour"), p.icon("▤", "Align left", { press: true }), p.icon("▥", "Align centre", { press: false }), p.icon("▦", "Align right", { press: false }), p.icon("•", "Bulleted list"), p.icon("1.", "Numbered list")]) +
      `<header>${p.field("Document title", { how: "aria", value: p.pick(THINGS) })}${p.btn("Share", { color: "blue" })}${p.icon("💬", "Comments")}</header><main><div contenteditable="true" role="textbox" aria-multiline="true" aria-label="Document" data-k="${p.key()}" class="doc">Once upon a time</div></main>`;
  },
  sheet(p) {
    return p.bar("Tools", [p.icon("↶", "Undo"), p.icon("B", "Bold"), p.icon("%", "Percent"), p.icon("Σ", "Sum"), p.icon("⇅", "Sort"), p.icon("▽", "Filter")]) + `${p.field("Name box", { how: "aria", value: "A1" })}${p.field("Formula", { how: "aria" })}<table role="grid" aria-label="Sheet"><thead><tr><th></th>${"ABCDEF".split("").map((c) => `<th scope="col">${c}</th>`).join("")}</tr></thead><tbody>${Array.from({ length: 9 }, (_, i) => `<tr><th scope="row">${i + 1}</th>${"ABCDEF".split("").map(() => `<td tabindex="0" data-k="${p.key()}">${Math.floor(p.r() * 900)}</td>`).join("")}</tr>`).join("")}</tbody></table>${p.tabs(["Sheet 1", "Sheet 2", "Summary"])}${p.icon("+", "Add sheet")}`;
  },
  files(p) {
    return p.bar("Files", [p.btn("New", { pop: true, color: "blue" }), p.btn("Upload"), p.btn("Share"), p.btn("Download"), p.btn("Rename"), p.btn("Delete"), p.icon("☰", "List view"), p.icon("▦", "Grid view")]) + `<div class="cols">${p.nav(["My files", "Shared", "Recent", "Starred", "Bin"])}<main><nav aria-label="Path">${p.link("My files")} › ${p.link("Projects")}</nav><table><thead><tr><th>${p.btn("Name")}</th><th>${p.btn("Modified")}</th><th>${p.btn("Size")}</th><th></th></tr></thead><tbody>${p.some(THINGS, 8).map((t) => `<tr><td>${p.check("").replace("<input", `<input aria-label="Select ${t}"`)}${p.link(`${t}.${p.pick(["docx", "pdf", "xlsx", "png"])}`)}</td><td>${1 + Math.floor(p.r() * 28)} December</td><td>${Math.floor(p.r() * 900)} KB</td><td>${p.icon("⋮", "More", { pop: true })}</td></tr>`).join("")}</tbody></table></main></div>`;
  },
  calendar(p) {
    return `<header>${p.btn("Today")} ${p.icon("‹", "Previous month")} ${p.icon("›", "Next month")} <h2>December 2026</h2> ${p.select("View", ["Day", "Week", "Month", "Year"], { how: "aria" })} ${p.btn("Create event", { color: "blue" })}</header><table role="grid"><thead><tr>${["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((d) => `<th>${d}</th>`).join("")}</tr></thead><tbody>${Array.from({ length: 5 }, (_, w) => `<tr>${Array.from({ length: 7 }, (_, d) => { const n = w * 7 + d; return `<td>${n >= 1 && n <= 31 ? `${p.btn(String(n))}${p.chance(0.15) ? p.btn(p.pick(THINGS), { color: p.pick(["green", "purple", "orange"]) }) : ""}` : ""}</td>`; }).join("")}</tr>`).join("")}</tbody></table>`;
  },
  video(p) {
    return `<header>${p.icon("☰", "Guide")}${p.field("Search", { how: "aria" })}${p.icon("🔍", "Search")}${p.icon("🎤", "Search with your voice")}${p.icon("🔔", "Notifications")}</header><main><div class="pic big"></div>${p.bar("Player", [p.icon("▶", "Play"), p.icon("⏭", "Next"), p.icon("🔊", "Mute"), p.slider("Seek", 10), p.icon("CC", "Subtitles"), p.icon("⚙", "Settings"), p.icon("⛶", "Full screen")])}<h1>How to sharpen a knife</h1>${p.link(p.who())} ${p.btn("Subscribe", { color: "red" })} ${p.btn("Like")} ${p.btn("Dislike")} ${p.btn("Share")} ${p.btn("Save")}<h3>Comments</h3>${p.field("Add a comment", { how: "hint" })}${p.some(PEOPLE, 3).map((w) => `<article aria-label="Comment by ${w}"><b>${w}</b><p>Very clear, thank you</p>${p.icon("👍", "Like this comment")} ${p.btn("Reply")}</article>`).join("")}</main><aside aria-label="Up next">${p.some(["Bread for beginners", "Ten knots to know", "Fix a flat tyre", "Paint a wall", "Learn to juggle"], 4).map((t) => p.link(t)).join("")}</aside>`;
  },
  music(p) {
    return `<div class="cols">${p.nav(["Home", "Search", "Your library", "Liked songs"])}<main><h1>Evening mix</h1>${p.icon("▶", "Play", { color: "green" })} ${p.icon("🔀", "Shuffle")} ${p.icon("♡", "Save to library")}<table><tbody>${p.some(["Blue hour", "Slow river", "Paper moon", "Northern road", "Second summer", "Glass house", "Quiet harbour"], 6).map((s, i) => `<tr><td>${i + 1}</td><td>${p.link(s)}</td><td>${p.who()}</td><td>3:${10 + i}</td><td>${p.icon("♡", "Like")}</td><td>${p.icon("⋯", "More", { pop: true })}</td></tr>`).join("")}</tbody></table></main></div>` + p.bar("Player", [p.icon("⏮", "Previous"), p.icon("⏸", "Pause"), p.icon("⏭", "Next"), p.slider("Song position"), p.slider("Volume", 70), p.icon("≡", "Queue")]);
  },
  board(p) {
    return `<header><h1>Release board</h1>${p.field("Filter cards", { how: "hint" })}${p.btn("Invite")}</header><div class="cols">${["To do", "Doing", "Review", "Done"].map((c) => `<section aria-label="${c}"><h2>${c}</h2>${p.some(THINGS, 3).map((t) => `<div class="card" role="group" aria-label="${t}">${p.link(t)} ${p.icon("✎", "Edit")}</div>`).join("")}${p.btn("Add a card")}</section>`).join("")}</div>`;
  },
  table(p) {
    return `<header><h1>Customers</h1>${p.field("Search customers", { how: "aria" })}${p.btn("Add customer", { color: "green" })}${p.btn("Export")}</header><table><thead><tr><th>${p.btn("Name")}</th><th>${p.btn("Status")}</th><th>${p.btn("Orders")}</th><th>Actions</th></tr></thead><tbody>${p.some(PEOPLE, 9).map((w) => `<tr><td>${w} ${p.pick(LAST)}</td><td>${p.pick(["Active", "Paused"])}</td><td>${Math.floor(p.r() * 40)}</td><td>${p.btn("View")} ${p.btn("Edit")} ${p.btn("Delete", { color: p.pick([undefined, "red"]) })}</td></tr>`).join("")}</tbody></table><footer>${p.btn("Previous", { off: true })} ${["1", "2", "3"].map((n) => p.btn(n)).join(" ")} ${p.btn("Next")} ${p.select("Rows per page", ["10", "25", "50"])}</footer>`;
  },
  search(p) {
    return `<header>${p.field("Search the web", { how: "aria", value: "garden shed" })}${p.icon("🔍", "Search")}</header>${p.tabs(["All", "Images", "News", "Maps", "Videos"])}<main>${["How to build a garden shed", "Garden sheds - buy online", "Shed plans and drawings", "Do I need a permit for a shed?", "Ten small shed ideas", "Shed foundations explained"].map((t) => `<div class="res"><h3>${p.link(t)}</h3><p>A short text about it, with a few words from the page.</p></div>`).join("")}<nav aria-label="Pages">${["1", "2", "3", "4"].map((n) => p.link(n, { aria: `Page ${n}` })).join(" ")} ${p.link("Next")}</nav></main>`;
  },
  dialog(p) {
    const what = p.pick([["Unsaved changes", "Do you want to save your changes?", ["Save", "Do not save", "Cancel"]], ["Delete file?", "The file will be moved to the bin.", ["Delete", "Cancel"]], ["Allow cookies", "We use cookies to make this page work.", ["Accept all", "Reject all", "Settings"]], ["Rename", "New name", ["OK", "Cancel"]]]);
    return `<main aria-hidden="false">${kinds.table(p)}</main><div class="shade"></div><div role="dialog" aria-modal="true" aria-label="${what[0]}" class="modal"><h2>${what[0]}</h2><p>${what[1]}</p>${what[0] === "Rename" ? p.field("File name") : ""}${what[2].map((b, i) => p.btn(b, { color: i ? undefined : "blue" })).join(" ")} ${p.icon("✕", "Close")}</div>`;
  },
  menu(p) {
    return `${kinds.files(p)}<div role="menu" aria-label="File" class="pop">${["Open", "Open with", "Download", "Rename", "Move to", "Make a copy", "Share", "Details", "Delete"].map((m) => `<div role="menuitem" tabindex="0" data-k="${p.key()}">${m}</div>`).join("")}</div>`;
  },
  dashboard(p) {
    return `<header><h1>Overview</h1>${p.select("Period", ["Today", "Last 7 days", "Last 30 days"], { how: "aria" })}${p.btn("Refresh")}</header><div class="grid">${["Visitors", "Sales", "Orders", "Returns", "Messages", "Errors"].map((c) => `<section class="card" aria-label="${c}"><h3>${c}</h3><b>${Math.floor(p.r() * 9000)}</b> ${p.link("Details")} ${p.icon("⋮", "Options", { pop: true })}</section>`).join("")}</div>`;
  },
  booking(p) {
    return `<main><h1>Find a trip</h1>${p.tabs(["Flights", "Trains", "Hotels"])}${["Return", "One way"].map((s) => p.check(s, { type: "radio", name: "w" })).join("")}${p.field("From", { how: "beside" })}${p.icon("⇄", "Swap")}${p.field("To", { how: "beside" })}${p.field("Departure", { type: "date" })}${p.field("Return date", { type: "date" })}${p.select("Travellers", ["1 adult", "2 adults", "3 adults"])}${p.check("Direct only")}${p.btn("Search", { color: "orange" })}<ul>${["06:40", "09:15", "13:30", "18:05"].map((t) => `<li class="line"><b>${t}</b> <span>1 h 50</span> <span>${60 + Math.floor(p.r() * 200)}</span> ${p.btn("Details")} ${p.btn("Select", { color: "blue" })}</li>`).join("")}</ul></main>`;
  },
  code(p) {
    return `<header>${p.field("Search or jump to", { how: "aria" })}${p.link("Pull requests")}${p.link("Issues")}${p.icon("+", "Create new", { pop: true })}</header><main><h1>${p.link("garden-app")}</h1>${p.tabs(["Code", "Issues 14", "Pull requests 3", "Actions", "Settings"])}${p.btn("main", { pop: true })} ${p.btn("Go to file")} ${p.btn("Code", { color: "green", pop: true })} ${p.btn("Star")} ${p.btn("Fork")} ${p.btn("Watch")}<table><tbody>${["src", "tests", "docs", "README.md", "LICENSE", "package.json"].map((f) => `<tr><td>${p.link(f)}</td><td>${p.link("Tidy up")}</td><td>${1 + Math.floor(p.r() * 11)} days ago</td></tr>`).join("")}</tbody></table></main>`;
  },
  news(p) {
    return `<header>${p.link("News")}${p.link("Sport")}${p.link("Weather")}${p.link("Culture")}${p.icon("🔍", "Search")}${p.btn("Subscribe", { color: "red" })}</header><main>${["Bridge reopens after two years", "Rain expected in the north", "Local team wins the cup", "New library for the old town", "Museum shows forgotten maps"].map((t) => `<article aria-label="${t}"><h2>${p.link(t)}</h2><p>The first lines of the story.</p>${p.link("Read more")} ${p.icon("🔖", "Save article")}</article>`).join("")}</main>`;
  },
};

const STYLES = [
  "body{font:15px/1.5 Segoe UI,Arial,sans-serif;background:#fff;color:#222}button{background:#eee;border:1px solid #bbb;border-radius:6px;padding:6px 12px}a{color:#1a56c4}",
  "body{font:14px/1.4 Arial,sans-serif;background:#f4f4f6;color:#111}button{background:#fff;border:1px solid #999;padding:4px 9px}a{color:#333}",
  "body{font:15px/1.6 Verdana,sans-serif;background:#1d1f24;color:#eee}button{background:#33363d;color:#eee;border:0;border-radius:14px;padding:7px 14px}a{color:#9ab}input,select,textarea{background:#2a2c31;color:#eee;border:1px solid #555}",
  "body{font:17px/1.6 Georgia,serif;background:#fffdf6;color:#222}button{background:#e7e2d4;border:0;padding:9px 16px}a{color:#444}",
];
const LAYOUT = ".cols{display:flex;gap:24px;align-items:flex-start}main{flex:1}nav{display:flex;gap:10px;flex-wrap:wrap}.cols>nav{flex-direction:column;min-width:130px}.bar{display:flex;gap:7px;flex-wrap:wrap;align-items:center;padding:6px 0}header,footer{display:flex;gap:12px;align-items:center;flex-wrap:wrap}.grid{display:grid;grid-template-columns:repeat(3,1fr);gap:16px}.card,article,.res{border:1px solid #8884;padding:9px;margin:8px 0}.pic{width:120px;height:60px;background:#c9c9c9}.big{width:420px;height:150px}.line{display:flex;gap:10px;align-items:center;padding:5px;list-style:none}ul{padding:0}.f{display:flex;gap:10px;align-items:center;margin:7px 0}.c{display:inline-flex;gap:6px;margin:4px 12px 4px 0;align-items:center}.sw{display:flex;justify-content:space-between;max-width:430px;margin:8px 0}.switch{width:42px;height:22px}.switch[aria-checked=true]{background:#1a66d6}.tabs{display:flex;gap:18px;margin:8px 0}[role=tab][aria-selected=true]{font-weight:bold;border-bottom:2px solid}td,th{padding:4px 12px;text-align:left}.tiles{display:flex;gap:12px}.tile{width:190px;height:110px;background:#445;color:#fff;padding:8px}.modal{position:fixed;left:32%;top:26%;width:36%;background:#fff;color:#111;border:1px solid #555;padding:22px;z-index:9}.shade{position:fixed;inset:0;background:#0006;z-index:8}.pop{position:absolute;left:180px;top:90px;width:190px;background:#fff;color:#111;border:1px solid #777;z-index:9}.pop>div{padding:6px 12px}.doc{min-height:160px;border:1px solid #999;padding:20px}.bubble{background:#8883;padding:7px;max-width:60%}";
const SCRIPT = `
const tell=(k,how,v)=>{fetch('/hit?k='+encodeURIComponent(k)+'&how='+how+'&v='+encodeURIComponent(v??''),{keepalive:true}).catch(()=>{})};
const key=(e)=>{const t=e.target.closest('[data-k]');return t&&t.dataset.k};
document.addEventListener('click',(e)=>{const k=key(e);if(!k)return;const t=e.target.closest('[data-k]');if(t.tagName==='A')e.preventDefault();if(t.getAttribute('role')==='switch')t.setAttribute('aria-checked',t.getAttribute('aria-checked')!=='true');if(t.hasAttribute('aria-pressed'))t.setAttribute('aria-pressed',t.getAttribute('aria-pressed')!=='true');if(t.getAttribute('role')==='tab'){t.parentNode.querySelectorAll('[role=tab]').forEach(x=>x.setAttribute('aria-selected',x===t))}document.getElementById('said').textContent='Used '+k+' '+(++n);tell(k,'click')});
let n=0;document.addEventListener('dblclick',(e)=>{const k=key(e);k&&tell(k,'double')});
document.addEventListener('contextmenu',(e)=>{const k=key(e);e.preventDefault();if(k){document.getElementById('said').textContent='Menu '+k+' '+(++n);tell(k,'right')}});
document.addEventListener('change',(e)=>{const k=key(e);k&&tell(k,'change',e.target.type==='checkbox'||e.target.type==='radio'?e.target.checked:e.target.value)});
document.addEventListener('input',(e)=>{const k=key(e);k&&tell(k,'input',e.target.value??e.target.textContent)});
document.addEventListener('focusin',(e)=>{const k=key(e);k&&tell(k,'focus')});
const what=(e)=>{const t=e.tagName,r=e.getAttribute('role');if(r==='switch')return'switch';if(r==='tab')return'tab';if(r==='menuitem')return'menu item';if(t==='A')return'link';if(t==='SELECT')return'list';if(t==='TEXTAREA'||r==='textbox')return'box';if(t==='INPUT')return{checkbox:'checkbox',radio:'option',range:'slider',date:'date'}[e.type]||'box';return t==='BUTTON'?'button':'other'};
const called=(e)=>{const by=e.getAttribute('aria-labelledby');const l=e.labels&&e.labels[0];return(e.getAttribute('aria-label')||(by&&document.getElementById(by).textContent)||(l&&l.textContent)||(/^(INPUT|SELECT|TEXTAREA)$/.test(e.tagName)?e.placeholder:e.textContent)||e.title||'').trim()};
const inView=(e)=>{const b=e.getBoundingClientRect();const x=b.x+b.width/2,y=b.y+b.height/2;const o=document.elementFromPoint(x,y);return b.width>3&&b.height>3&&x>0&&y>0&&x<innerWidth&&y<innerHeight&&!!o&&(e.contains(o)||o.contains(e))};
const covered=(e)=>{const m=document.querySelector('[aria-modal=true]');if(m&&!m.contains(e))return true;const b=e.getBoundingClientRect();const x=b.x+b.width/2,y=b.y+b.height/2;return x>0&&y>0&&x<innerWidth&&y<innerHeight&&!inView(e)};
addEventListener('load',()=>setTimeout(()=>{fetch('/list',{method:'POST',body:JSON.stringify([...document.querySelectorAll('[data-k]')].map((e)=>({k:e.dataset.k,kind:what(e),name:called(e),off:!!e.disabled,view:inView(e),covered:covered(e),options:e.tagName==='SELECT'?[...e.options].map((o)=>o.text):[]})))}).catch(()=>{})},150));`;

export const KINDS = Object.keys(kinds);
export function page(kind, seed) {
  const p = new Page(seed * 97 + KINDS.indexOf(kind) * 13 + 1);
  const style = STYLES[seed % STYLES.length];
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${kind} ${seed}</title><style>${style}${LAYOUT}</style></head><body>${kinds[kind](p)}<p id="said" role="status">Ready</p><script>${SCRIPT}</script></body></html>`;
}
if (process.argv[1]?.endsWith("pages.mjs")) {
  const [, , out, count = "6"] = process.argv;
  mkdirSync(out, { recursive: true });
  for (const k of KINDS) for (let s = 1; s <= Number(count); s++) writeFileSync(join(out, `${k}-${s}.html`), page(k, s));
  console.log(`${KINDS.length} kinds, ${count} of each`);
}
