pub(super) const GRAPH_CANVAS_SCRIPT: &str = r##"
if (window.__orynthiaGraphCleanup) {
    window.__orynthiaGraphCleanup();
    window.__orynthiaGraphCleanup = null;
}
const raw = await dioxus.recv();
const data = JSON.parse(raw);
const canvas = document.getElementById("orynthia-graph-canvas");
if (!canvas) return;
const ctx = canvas.getContext("2d", { desynchronized: !!data.gpu, alpha: true });
if (!ctx) return;

const cfg = data.settings || {};
const dpr = window.devicePixelRatio || 1;
const resize = () => {
    const rect = canvas.getBoundingClientRect();
    canvas.width = Math.max(1, Math.floor(rect.width * dpr));
    canvas.height = Math.max(1, Math.floor(rect.height * dpr));
    wake();
};

const nonCenter = data.nodes.filter(n => !n.is_center);
let nonCenterIdx = 0;
const nodes = data.nodes.map((n) => {
    if (n.is_center && cfg.is_local) {
        return { ...n, x: 0, y: 0, vx: 0, vy: 0 };
    }
    const idx = nonCenterIdx++;
    if (cfg.is_local) {
        const count = Math.max(1, nonCenter.length);
        const angle = (idx / count) * Math.PI * 2 - Math.PI / 2;
        const radius = cfg.link_distance || 145;
        return { ...n, x: Math.cos(angle) * radius, y: Math.sin(angle) * radius, vx: 0, vy: 0 };
    }
    // Golden-angle spiral spreads large global graphs evenly instead of cramming nodes into a small ring
    const angle = idx * 2.399963229728653;
    const radius = 36 + Math.sqrt(idx + 1) * 44;
    return { ...n, x: Math.cos(angle) * radius, y: Math.sin(angle) * radius, vx: 0, vy: 0 };
});
const byId = new Map(nodes.map(n => [n.id, n]));
const edges = data.edges.map(e => ({ s: byId.get(e.source), t: byId.get(e.target) })).filter(e => e.s && e.t);

const neighbors = new Map(nodes.map(n => [n.id, new Set()]));
for (const e of edges) {
    neighbors.get(e.s.id)?.add(e.t.id);
    neighbors.get(e.t.id)?.add(e.s.id);
}

let camX = 0, camY = 0, zoom = 1;
let userInteracted = false;
let autoFitTicks = 0;
function fitToViewport(immediate) {
    const r = canvas.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0 || nodes.length === 0) return;
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const n of nodes) {
        if (n.x < minX) minX = n.x;
        if (n.x > maxX) maxX = n.x;
        if (n.y < minY) minY = n.y;
        if (n.y > maxY) maxY = n.y;
    }
    const pad = 64;
    const spanX = Math.max(180, (maxX - minX) + pad * 2);
    const spanY = Math.max(180, (maxY - minY) + pad * 2);
    const targetZoom = Math.max(0.05, Math.min(1.15, Math.min(r.width / spanX, r.height / spanY)));
    const targetCamX = -((minX + maxX) * 0.5) * targetZoom;
    const targetCamY = -((minY + maxY) * 0.5) * targetZoom;
    if (immediate) {
        zoom = targetZoom;
        camX = targetCamX;
        camY = targetCamY;
    } else {
        zoom += (targetZoom - zoom) * 0.22;
        camX += (targetCamX - camX) * 0.22;
        camY += (targetCamY - camY) * 0.22;
    }
}
fitToViewport(true);
let dragging = false, draggedNode = null, moved = false, dragX = 0, dragY = 0;
let hovered = null;
let settledFrames = 0;
let frameId = 0;

function wake() {
    settledFrames = 0;
    if (!frameId) {
        frameId = requestAnimationFrame(tick);
    }
}

const ro = new ResizeObserver(resize);
ro.observe(canvas);
resize();

const screenToWorld = (sx, sy) => {
    const rect = canvas.getBoundingClientRect();
    return {
        x: (sx - rect.width / 2 - camX) / zoom,
        y: (sy - rect.height / 2 - camY) / zoom,
    };
};

const onMouseDown = (e) => {
    userInteracted = true;
    const rect = canvas.getBoundingClientRect();
    const w = screenToWorld(e.clientX - rect.left, e.clientY - rect.top);
    const hitR = ((cfg.node_size || 6) + 7) / zoom;
    draggedNode = nodes.find(n => Math.hypot(n.x - w.x, n.y - w.y) <= hitR) || null;
    dragging = true; moved = false;
    dragX = e.clientX; dragY = e.clientY;
    canvas.style.cursor = "grabbing";
    wake();
};
const onMouseMove = (e) => {
    const rect = canvas.getBoundingClientRect();
    const w = screenToWorld(e.clientX - rect.left, e.clientY - rect.top);
    if (dragging) {
        const dx = e.clientX - dragX;
        const dy = e.clientY - dragY;
        if (Math.abs(dx) > 2 || Math.abs(dy) > 2) moved = true;
        if (draggedNode) {
            draggedNode.x = w.x;
            draggedNode.y = w.y;
            draggedNode.vx = 0;
            draggedNode.vy = 0;
        } else {
            camX += dx; camY += dy;
        }
        dragX = e.clientX; dragY = e.clientY;
        wake();
        return;
    }
    const prev = hovered;
    const hitR = ((cfg.node_size || 6) + 7) / zoom;
    hovered = nodes.find(n => Math.hypot(n.x - w.x, n.y - w.y) <= hitR) || null;
    canvas.style.cursor = hovered ? "pointer" : "grab";
    if (hovered !== prev) wake();
};
const onMouseUp = () => {
    dragging = false;
    draggedNode = null;
    canvas.style.cursor = hovered ? "pointer" : "grab";
};
const onClick = () => {
    if (!moved && hovered) {
        dioxus.send(hovered.path);
    }
};
const onWheel = (e) => {
    e.preventDefault();
    userInteracted = true;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left - rect.width / 2;
    const my = e.clientY - rect.top - rect.height / 2;
    const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
    const nextZoom = zoom * factor;
    if (nextZoom > 1e-6 && nextZoom < 1e6) {
        const ratio = nextZoom / zoom;
        camX = mx - (mx - camX) * ratio;
        camY = my - (my - camY) * ratio;
        zoom = nextZoom;
    }
    wake();
};

canvas.addEventListener("mousedown", onMouseDown);
window.addEventListener("mousemove", onMouseMove);
window.addEventListener("mouseup", onMouseUp);
canvas.addEventListener("click", onClick);
canvas.addEventListener("wheel", onWheel, { passive: false });

window.__orynthiaGraphCleanup = () => {
    if (frameId) cancelAnimationFrame(frameId);
    frameId = 0;
    ro.disconnect();
    canvas.removeEventListener("mousedown", onMouseDown);
    window.removeEventListener("mousemove", onMouseMove);
    window.removeEventListener("mouseup", onMouseUp);
    canvas.removeEventListener("click", onClick);
    canvas.removeEventListener("wheel", onWheel);
};

const accent = data.dark ? "#8b5cf6" : "#7c5cff";
const nodeFill = data.dark ? "#a1a1aa" : "#52525b";
const dimNodeFill = data.dark ? "rgba(161,161,170,0.22)" : "rgba(82,82,91,0.22)";
const edgeColor = data.dark ? "rgba(161,161,170,0.24)" : "rgba(82,82,91,0.22)";
const dimEdgeColor = data.dark ? "rgba(161,161,170,0.07)" : "rgba(82,82,91,0.07)";
const labelColor = data.dark ? "#e4e4e7" : "#18181b";
const dimLabelColor = data.dark ? "rgba(228,228,231,0.28)" : "rgba(24,24,27,0.28)";

const repel = cfg.repel_force || 950;
const linkDist = cfg.link_distance || 145;
const baseCenterF = cfg.center_force || 0.002;
const centerF = cfg.is_local
    ? baseCenterF
    : Math.max(baseCenterF, Math.min(0.014, baseCenterF + nodes.length * 0.00004));
const baseR = cfg.node_size || 6;
const edgeW = cfg.link_thickness || 1.0;

function tick() {
    frameId = 0;
    if (!canvas.isConnected) {
        ro.disconnect();
        return;
    }

    let energy = 0;
    for (let i = 0; i < nodes.length; i++) {
        const a = nodes[i];
        if (a.is_center && cfg.is_local) {
            a.x = 0; a.y = 0; a.vx = 0; a.vy = 0;
            continue;
        }
        a.vx += -a.x * centerF;
        a.vy += -a.y * centerF;
        for (let j = i + 1; j < nodes.length; j++) {
            const b = nodes[j];
            const dx = a.x - b.x, dy = a.y - b.y;
            const d2 = dx * dx + dy * dy + 1;
            const f = repel / d2;
            a.vx += dx * f; a.vy += dy * f;
            if (!(b.is_center && cfg.is_local)) {
                b.vx -= dx * f; b.vy -= dy * f;
            }
        }
    }
    for (const e of edges) {
        const dx = e.t.x - e.s.x, dy = e.t.y - e.s.y;
        const d = Math.hypot(dx, dy) || 1;
        const f = (d - linkDist) * 0.02;
        const fx = (dx / d) * f, fy = (dy / d) * f;
        if (!(e.s.is_center && cfg.is_local)) { e.s.vx += fx; e.s.vy += fy; }
        if (!(e.t.is_center && cfg.is_local)) { e.t.vx -= fx; e.t.vy -= fy; }
    }
    for (const n of nodes) {
        if (n === draggedNode) { n.vx = 0; n.vy = 0; continue; }
        n.vx *= 0.82; n.vy *= 0.82;
        n.x += n.vx; n.y += n.vy;
        energy += Math.abs(n.vx) + Math.abs(n.vy);
    }
    if (!userInteracted && autoFitTicks < 60) {
        autoFitTicks++;
        fitToViewport(false);
    }

    const w = canvas.width / dpr;
    const h = canvas.height / dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.translate(w / 2 + camX, h / 2 + camY);
    ctx.scale(zoom, zoom);

    ctx.lineWidth = edgeW / zoom;
    for (const e of edges) {
        const isHi = hovered && (e.s === hovered || e.t === hovered);
        ctx.strokeStyle = hovered ? (isHi ? accent : dimEdgeColor) : edgeColor;
        ctx.beginPath();
        ctx.moveTo(e.s.x, e.s.y);
        ctx.lineTo(e.t.x, e.t.y);
        ctx.stroke();

        if (cfg.arrows) {
            const dx = e.t.x - e.s.x, dy = e.t.y - e.s.y;
            const len = Math.hypot(dx, dy) || 1;
            const ux = dx / len, uy = dy / len;
            const rT = e.t.is_center ? baseR * 1.65 : baseR;
            const ax = e.t.x - ux * (rT + 3);
            const ay = e.t.y - uy * (rT + 3);
            const arrowLen = 6 / zoom;
            ctx.beginPath();
            ctx.moveTo(ax, ay);
            ctx.lineTo(ax - ux * arrowLen - uy * arrowLen * 0.5, ay - uy * arrowLen + ux * arrowLen * 0.5);
            ctx.moveTo(ax, ay);
            ctx.lineTo(ax - ux * arrowLen + uy * arrowLen * 0.5, ay - uy * arrowLen - ux * arrowLen * 0.5);
            ctx.stroke();
        }
    }

    const showLabels = cfg.show_labels !== false && zoom > 0.08;
    const fontPx = Math.max(2, Math.min(48, 11 / Math.sqrt(zoom))).toFixed(2);
    ctx.font = `${fontPx}px Segoe UI, sans-serif`;
    ctx.textAlign = "center";
    for (const n of nodes) {
        const isHover = n === hovered;
        const isNb = hovered && neighbors.get(hovered.id)?.has(n.id);
        const r = n.is_center ? baseR * 1.65 : (isHover ? baseR * 1.25 : baseR);
        if (n.is_center) {
            ctx.fillStyle = data.dark ? "rgba(139, 92, 246, 0.22)" : "rgba(124, 92, 255, 0.16)";
            ctx.beginPath();
            ctx.arc(n.x, n.y, r * 1.75, 0, Math.PI * 2);
            ctx.fill();
        }
        const kindFill = n.kind === "PDF"
            ? (data.dark ? "#f43f5e" : "#e11d48")
            : n.kind === "Canvas"
                ? (data.dark ? "#10b981" : "#059669")
                : (n.kind === "DB" || n.kind === "Database")
                    ? (data.dark ? "#0ea5e9" : "#0284c7")
                    : nodeFill;
        ctx.fillStyle = (n.is_center || isHover)
            ? accent
            : (hovered ? (isNb ? kindFill : dimNodeFill) : kindFill);
        ctx.beginPath();
        ctx.arc(n.x, n.y, r, 0, Math.PI * 2);
        ctx.fill();

        if (showLabels) {
            ctx.fillStyle = isHover
                ? accent
                : (hovered ? (isNb ? labelColor : dimLabelColor) : labelColor);
            ctx.fillText(n.title, n.x, n.y + r + 13);
        }
    }

    if (energy > 0.05 || dragging) {
        settledFrames = 0;
        frameId = requestAnimationFrame(tick);
    } else if (settledFrames < 10) {
        settledFrames++;
        frameId = requestAnimationFrame(tick);
    }
}
wake();
"##;
