#!/usr/bin/env python3
"""Writes stencils/src/bpmn/*.svg and order.txt: the BPMN notation masters, drawn from plain geometry.

Provenance: every shape below is drawn by this script for this project (circles, polygons, rectangles, lines), from the textbook description
of the notation (a start event is a thin circle, an end event a thick one, a gateway a diamond with a sign inside, and so on). Nothing is
traced, converted or copied from any tool's artwork or from the specification's figures (AGENTS.md rules 16 and 21). The master NAMES are
the contract with `layoutcraft-bpmn/src/notation.rs`: change one here and change it there.

Run from the repository root:  python tools/make-bpmn-stencil-sources.py
Then build the stencil (stencils/README.md).
"""
import math
import os
import sys

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "stencils", "src", "bpmn")
STROKE = 'stroke="#000000" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"'
THIN = 'stroke="#000000" stroke-width="1" stroke-linejoin="round" stroke-linecap="round"'
NONE = 'fill="none"'
WHITE = 'fill="#ffffff"'
BLACK = 'fill="#000000"'

masters = []  # (name, svg)


def svg(width, height, body, points=None):
    extra = ""
    if points:
        extra = '<g id="connection-points">' + "".join(f'<circle cx="{x}" cy="{y}" r="1"/>' for x, y in points) + "</g>"
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{body}{extra}</svg>'


def add(name, text):
    masters.append((name, text))


def num(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def poly(points, fill, stroke=THIN):
    return f'<polygon points="{" ".join(num(x) + "," + num(y) for x, y in points)}" {fill} {stroke}/>'


def line(x1, y1, x2, y2, stroke=THIN):
    return f'<line x1="{num(x1)}" y1="{num(y1)}" x2="{num(x2)}" y2="{num(y2)}" {stroke}/>'


def circle(cx, cy, r, fill, stroke=THIN, extra=""):
    return f'<circle cx="{num(cx)}" cy="{num(cy)}" r="{num(r)}" {fill} {stroke} {extra}/>'


def rect(x, y, w, h, fill, stroke=THIN, rx=0, extra=""):
    return f'<rect x="{num(x)}" y="{num(y)}" width="{num(w)}" height="{num(h)}" rx="{num(rx)}" {fill} {stroke} {extra}/>'


def path(d, fill, stroke=THIN):
    return f'<path d="{d}" {fill} {stroke}/>'


# ---- event markers (drawn in a 36 x 36 box around the centre 18,18) -------------------------------------------------------------------------

def marker(kind, throwing, cx=18, cy=18, s=1.0):
    """The marker of an event definition. A throwing event draws it solid; a catching one draws it as an outline."""
    fill = BLACK if throwing else WHITE
    ink = '#ffffff' if throwing else '#000000'
    thin_ink = f'stroke="{ink}" stroke-width="1" stroke-linejoin="round" stroke-linecap="round"'

    def p(x, y):
        return (cx + (x - 18) * s, cy + (y - 18) * s)

    def pts(*points):
        return [p(x, y) for x, y in points]

    if kind == "message":
        left, top, right, bottom = p(10, 12.5), p(10, 12.5), p(26, 24), p(26, 24)
        body = rect(left[0], top[1], right[0] - left[0], bottom[1] - top[1], fill)
        a, b, c = p(10, 12.5), p(18, 19), p(26, 12.5)
        body += f'<polyline points="{num(a[0])},{num(a[1])} {num(b[0])},{num(b[1])} {num(c[0])},{num(c[1])}" {NONE} {thin_ink}/>'
        return body
    if kind == "timer":
        body = circle(cx, cy, 9 * s, WHITE if not throwing else BLACK)
        for k in range(12):
            angle = k * math.pi / 6
            r1, r2 = (7 if k % 3 else 6) * s, 9 * s
            body += line(cx + r1 * math.sin(angle), cy - r1 * math.cos(angle), cx + r2 * math.sin(angle), cy - r2 * math.cos(angle), thin_ink if throwing else THIN)
        body += line(cx, cy, cx, cy - 6 * s, thin_ink if throwing else THIN) + line(cx, cy, cx + 4.5 * s, cy + 2 * s, thin_ink if throwing else THIN)
        return body
    if kind == "error":
        return poly(pts((10.5, 25), (14.5, 10.5), (19, 19), (23, 10.5), (26.5, 25), (22.5, 17), (19, 25), (14.5, 17)), fill)
    if kind == "escalation":
        return poly(pts((18, 8.5), (26, 26), (18, 20), (10, 26)), fill)
    if kind == "signal":
        return poly(pts((18, 9), (27, 25), (9, 25)), fill)
    if kind == "conditional":
        x0, y0 = p(11, 9)
        x1, y1 = p(25, 27)
        body = rect(x0, y0, x1 - x0, y1 - y0, WHITE if not throwing else BLACK)
        for y in (13, 17, 21, 25):
            a, b = p(13.5, y), p(22.5, y)
            body += line(a[0], a[1], b[0], b[1], thin_ink if throwing else THIN)
        return body
    if kind == "link":
        return poly(pts((9, 14), (19, 14), (19, 9), (28, 18), (19, 27), (19, 22), (9, 22)), fill)
    if kind == "terminate":
        return circle(cx, cy, 9 * s, BLACK)
    if kind == "cancel":
        w = f'stroke="{"#ffffff" if throwing else "#000000"}" stroke-width="3" stroke-linecap="round"'
        a, b, c, d = p(11.5, 11.5), p(24.5, 24.5), p(24.5, 11.5), p(11.5, 24.5)
        return line(a[0], a[1], b[0], b[1], w) + line(c[0], c[1], d[0], d[1], w)
    if kind == "compensation":
        return poly(pts((18, 18), (27, 11.5), (27, 24.5)), fill) + poly(pts((9, 18), (18, 11.5), (18, 24.5)), fill)
    if kind == "multiple":
        points = [(cx + 9 * s * math.sin(k * 2 * math.pi / 5), cy - 9 * s * math.cos(k * 2 * math.pi / 5)) for k in range(5)]
        return poly(points, fill)
    if kind == "parallel":
        return poly(pts((15.5, 9), (20.5, 9), (20.5, 15.5), (27, 15.5), (27, 20.5), (20.5, 20.5), (20.5, 27), (15.5, 27), (15.5, 20.5), (9, 20.5), (9, 15.5), (15.5, 15.5)), fill)
    return ""


EVENT_NAMES = {
    "none": "", "message": " message", "timer": " timer", "error": " error", "escalation": " escalation", "signal": " signal", "conditional": " conditional",
    "link": " link", "terminate": " terminate", "cancel": " cancel", "compensation": " compensation", "multiple": " multiple", "parallel": " parallel multiple",
}

# (position name, ring style, throwing, interrupting, definitions)
EVENTS = [
    ("Start event", "start", False, True, ["none", "message", "timer", "conditional", "signal", "multiple", "parallel", "error", "escalation", "compensation"]),
    ("Start event (non-interrupting)", "start", False, False, ["message", "timer", "conditional", "signal", "escalation", "multiple", "parallel"]),
    ("Intermediate catch event", "intermediate", False, True, ["none", "message", "timer", "conditional", "link", "signal", "multiple", "parallel"]),
    ("Intermediate throw event", "intermediate", True, True, ["none", "message", "escalation", "link", "compensation", "signal", "multiple"]),
    ("End event", "end", True, True, ["none", "message", "escalation", "error", "cancel", "compensation", "signal", "terminate", "multiple"]),
    ("Boundary event", "intermediate", False, True, ["message", "timer", "escalation", "error", "cancel", "compensation", "conditional", "signal", "multiple", "parallel"]),
    ("Boundary event (non-interrupting)", "intermediate", False, False, ["message", "timer", "escalation", "conditional", "signal", "multiple", "parallel"]),
]


def event(style, definition, throwing, interrupting):
    dash = "" if interrupting else 'stroke-dasharray="3 2"'
    if style == "start":
        body = circle(18, 18, 16.5, WHITE, STROKE, dash)
    elif style == "end":
        body = circle(18, 18, 16, WHITE, 'stroke="#000000" stroke-width="3.5"')
    else:
        body = circle(18, 18, 16.5, WHITE, STROKE, dash) + circle(18, 18, 13.5, NONE, THIN, dash)
    if definition != "none":
        body += marker(definition, throwing)
    r = 16 if style == "end" else 16.5
    return svg(36, 36, body, [(18, 18 - r), (18 + r, 18), (18, 18 + r), (18 - r, 18)])


for position, style, throwing, interrupting, definitions in EVENTS:
    for definition in definitions:
        add(position + EVENT_NAMES[definition], event(style, definition, throwing, interrupting))

# ---- gateways -------------------------------------------------------------------------------------------------------------------------------

GATE = [(25, 1), (49, 25), (25, 49), (1, 25)]


def gateway(sign):
    body = poly([(25, 1), (49, 25), (25, 49), (1, 25)], WHITE, STROKE)
    heavy = 'stroke="#000000" stroke-width="3" stroke-linecap="round"'
    if sign == "exclusive":
        body += line(16, 16, 34, 34, heavy) + line(34, 16, 16, 34, heavy)
    elif sign == "inclusive":
        body += circle(25, 25, 11, NONE, 'stroke="#000000" stroke-width="2.5"')
    elif sign == "parallel":
        body += line(25, 12, 25, 38, heavy) + line(12, 25, 38, 25, heavy)
    elif sign == "complex":
        body += line(25, 12, 25, 38, heavy) + line(12, 25, 38, 25, heavy) + line(16, 16, 34, 34, heavy) + line(34, 16, 16, 34, heavy)
    elif sign == "event":
        body += circle(25, 25, 14, NONE, THIN) + circle(25, 25, 11, NONE, THIN)
        body += poly([(25 + 7 * math.sin(k * 2 * math.pi / 5), 25 - 7 * math.cos(k * 2 * math.pi / 5)) for k in range(5)], WHITE)
    elif sign == "event-parallel":
        body += circle(25, 25, 14, NONE, THIN) + circle(25, 25, 11, NONE, THIN)
        body += poly([(23, 15), (27, 15), (27, 23), (35, 23), (35, 27), (27, 27), (27, 35), (23, 35), (23, 27), (15, 27), (15, 23), (23, 23)], WHITE)
    return svg(50, 50, body, GATE)


add("Exclusive gateway", gateway("exclusive"))
add("Exclusive gateway (no sign)", gateway("none"))
add("Inclusive gateway", gateway("inclusive"))
add("Parallel gateway", gateway("parallel"))
add("Complex gateway", gateway("complex"))
add("Event-based gateway", gateway("event"))
add("Parallel event-based gateway", gateway("event-parallel"))

# ---- activities -----------------------------------------------------------------------------------------------------------------------------

TASK_ICONS = {
    "": "",
    "user": circle(14, 13, 4.5, WHITE) + path("M6 27 Q6 19 14 19 Q22 19 22 27 Z", WHITE),
    "service": circle(16, 16, 5.5, WHITE) + circle(16, 16, 2.2, WHITE)
    + "".join(line(16 + 5.5 * math.cos(k * math.pi / 4), 16 + 5.5 * math.sin(k * math.pi / 4), 16 + 8.5 * math.cos(k * math.pi / 4), 16 + 8.5 * math.sin(k * math.pi / 4), 'stroke="#000000" stroke-width="3"') for k in range(8)),
    "send": rect(7, 10, 18, 12, BLACK) + f'<polyline points="7,10 16,17 25,10" {NONE} stroke="#ffffff" stroke-width="1" stroke-linejoin="round"/>',
    "receive": rect(7, 10, 18, 12, WHITE) + f'<polyline points="7,10 16,17 25,10" {NONE} {THIN}/>',
    "manual": path("M8 26 L8 16 L11 16 L11 11 L14 11 L14 9 L17 9 L17 11 L20 11 L20 16 L24 16 L24 26 Z", WHITE),
    "script": path("M9 7 L23 7 L23 25 L9 25 Z", WHITE) + "".join(line(12, y, 20, y) for y in (11, 15, 19)),
    "business rule": rect(7, 9, 18, 14, WHITE) + rect(7, 9, 18, 4.5, 'fill="#cccccc"') + line(7, 18, 25, 18) + line(14, 13.5, 14, 23),
}
TASK_TITLES = {"": "Task", "user": "User task", "service": "Service task", "send": "Send task", "receive": "Receive task", "manual": "Manual task", "script": "Script task", "business rule": "Business rule task"}

# the small signs at the bottom of an activity, from left to right
BOTTOM = {
    "loop": lambda x, y: path(f"M{num(x - 4)} {num(y - 3)} A5.5 5.5 0 1 1 {num(x - 1)} {num(y + 5)}", NONE, 'stroke="#000000" stroke-width="1.5" stroke-linecap="round"')
    + poly([(x - 6, y - 4), (x - 1, y - 6), (x - 2, y + 0.5)], BLACK),
    "parallel": lambda x, y: "".join(rect(x - 7 + 5.5 * k, y - 6, 3, 12, BLACK) for k in range(3)),
    "sequential": lambda x, y: "".join(rect(x - 6, y - 6.5 + 5 * k, 12, 3, BLACK) for k in range(3)),
    "compensation": lambda x, y: "".join(poly([(x - 7 + 7 * k, y), (x + 0 + 7 * k, y - 5), (x + 0 + 7 * k, y + 5)], WHITE) for k in range(2)),
    "collapsed": lambda x, y: rect(x - 7, y - 7, 14, 14, WHITE) + line(x - 4, y, x + 4, y) + line(x, y - 4, x, y + 4),
    "ad hoc": lambda x, y: path(f"M{num(x - 7)} {num(y + 1)} Q{num(x - 3.5)} {num(y - 5)} {num(x)} {num(y)} T{num(x + 7)} {num(y - 1)}", NONE, 'stroke="#000000" stroke-width="1.5" stroke-linecap="round"'),
}
LOOP_VARIANTS = [("", None), (", loop", "loop"), (", parallel multi-instance", "parallel"), (", sequential multi-instance", "sequential"),
                 (", compensation", "compensation")]


def activity(frame, icon, signs, width=100, height=80, dotted=False):
    rx = 10
    dash = 'stroke-dasharray="2 3"' if dotted else ""
    if frame == "call":
        body = rect(2, 2, width - 4, height - 4, WHITE, 'stroke="#000000" stroke-width="4"', rx)
    elif frame == "transaction":
        body = rect(2, 2, width - 4, height - 4, WHITE, STROKE, rx) + rect(5.5, 5.5, width - 11, height - 11, NONE, THIN, rx - 2)
    else:
        body = rect(2, 2, width - 4, height - 4, WHITE, STROKE, rx, dash)
    body += TASK_ICONS.get(icon, "")
    if signs:
        gap = 18
        x0 = width / 2 - gap * (len(signs) - 1) / 2
        for k, sign in enumerate(signs):
            body += BOTTOM[sign](x0 + k * gap, height - 12)
    return svg(width, height, body, [(width / 2, 2), (width - 2, height / 2), (width / 2, height - 2), (2, height / 2)])


for icon, title in TASK_TITLES.items():
    for suffix, sign in LOOP_VARIANTS:
        add(title + suffix, activity("task", icon, [sign] if sign else []))

for title, frame, extra, dotted in [("Collapsed sub-process", "task", [], False), ("Collapsed event sub-process", "task", [], True), ("Collapsed transaction", "transaction", [], False),
                                    ("Collapsed call activity", "call", [], False), ("Collapsed ad-hoc sub-process", "task", ["ad hoc"], False)]:
    for suffix, sign in LOOP_VARIANTS:
        signs = ([sign] if sign else []) + extra + ["collapsed"]
        add(title + suffix, activity(frame, "", signs, dotted=dotted))

# a call activity that calls a global task has no plus sign
for suffix, sign in LOOP_VARIANTS:
    add("Call activity" + suffix, activity("call", "", [sign] if sign else []))

add("Expanded sub-process", svg(300, 180, rect(2, 2, 296, 176, WHITE, STROKE, 10), [(150, 2), (298, 90), (150, 178), (2, 90)]))
add("Expanded event sub-process", svg(300, 180, rect(2, 2, 296, 176, WHITE, STROKE, 10, 'stroke-dasharray="2 3"'), [(150, 2), (298, 90), (150, 178), (2, 90)]))
add("Expanded transaction", svg(300, 180, rect(2, 2, 296, 176, WHITE, STROKE, 10) + rect(5.5, 5.5, 289, 169, NONE, THIN, 8), [(150, 2), (298, 90), (150, 178), (2, 90)]))
add("Expanded ad-hoc sub-process", svg(300, 180, rect(2, 2, 296, 176, WHITE, STROKE, 10) + BOTTOM["ad hoc"](150, 166), [(150, 2), (298, 90), (150, 178), (2, 90)]))

# ---- data, artifacts, pools -----------------------------------------------------------------------------------------------------------------

def data_object(kind, collection):
    body = path("M2 2 L24 2 L34 12 L34 48 L2 48 Z", WHITE, STROKE) + path("M24 2 L24 12 L34 12", NONE, THIN)
    if kind == "input":
        body += poly([(6, 7), (12, 7), (12, 5), (17, 9), (12, 13), (12, 11), (6, 11)], WHITE)
    elif kind == "output":
        body += poly([(6, 7), (12, 7), (12, 5), (17, 9), (12, 13), (12, 11), (6, 11)], BLACK)
    if collection:
        body += "".join(rect(11 + 6 * k, 38, 3, 8, BLACK) for k in range(3))
    return svg(36, 50, body, [(18, 2), (34, 28), (18, 48), (2, 28)])


for kind, title in [("", "Data object"), ("input", "Data input"), ("output", "Data output")]:
    add(title, data_object(kind, False))
    add(title + " collection", data_object(kind, True))

add("Data store", svg(50, 50, path("M2 10 L2 40 A23 7 0 0 0 48 40 L48 10 A23 7 0 0 0 2 10 Z", WHITE, STROKE) + path("M2 10 A23 7 0 0 0 48 10", NONE, THIN) + path("M2 16 A23 7 0 0 0 48 16", NONE, THIN), [(25, 3), (48, 25), (25, 47), (2, 25)]))
add("Text annotation", svg(100, 30, path("M18 2 L2 2 L2 28 L18 28", NONE, STROKE) + rect(0, 0, 100, 30, 'fill="#ffffff" fill-opacity="0"', 'stroke="none"'), [(2, 15)]))
add("Group", svg(200, 140, rect(2, 2, 196, 136, NONE, STROKE, 10, 'stroke-dasharray="10 3 2 3"'), [(100, 2), (198, 70), (100, 138), (2, 70)]))
add("Horizontal pool", svg(600, 200, rect(2, 2, 596, 196, WHITE, STROKE) + line(32, 2, 32, 198, STROKE), [(300, 2), (598, 100), (300, 198), (2, 100)]))
add("Horizontal lane", svg(570, 100, rect(2, 2, 566, 96, WHITE, STROKE) + line(32, 2, 32, 98, THIN), [(285, 2), (568, 50), (285, 98), (2, 50)]))
add("Vertical pool", svg(300, 400, rect(2, 2, 296, 396, WHITE, STROKE) + line(2, 32, 298, 32, STROKE), [(150, 2), (298, 200), (150, 398), (2, 200)]))
add("Vertical lane", svg(150, 370, rect(2, 2, 146, 366, WHITE, STROKE) + line(2, 32, 148, 32, THIN), [(75, 2), (148, 185), (75, 368), (2, 185)]))
add("Message", svg(40, 28, rect(2, 2, 36, 24, WHITE, STROKE) + f'<polyline points="2,2 20,16 38,2" {NONE} {THIN}/>', [(20, 2), (38, 14), (20, 26), (2, 14)]))

# ---- write ----------------------------------------------------------------------------------------------------------------------------------

names = [name for name, _ in masters]
assert len(set(names)) == len(names), "duplicate master names"
os.makedirs(OUT, exist_ok=True)
for old in os.listdir(OUT):
    if old.endswith(".svg") or old == "order.txt":
        os.remove(os.path.join(OUT, old))
for name, text in masters:
    with open(os.path.join(OUT, name + ".svg"), "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text + "\n")
with open(os.path.join(OUT, "order.txt"), "w", encoding="utf-8", newline="\n") as handle:
    handle.write("# the order of the BPMN masters in the Shapes panel (written by tools/make-bpmn-stencil-sources.py)\n")
    handle.write("\n".join(names) + "\n")
print(f"{len(masters)} masters written to {os.path.normpath(OUT)}", file=sys.stderr)
