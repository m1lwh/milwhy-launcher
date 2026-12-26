(function () {
  var canvas = document.getElementById("voxel-canvas");
  if (!canvas) return;
  var ctx = canvas.getContext("2d");

  var hudSeed = document.getElementById("hud-seed");
  var hudBlocks = document.getElementById("hud-blocks");
  var hudFps = document.getElementById("hud-fps");
  var dayToggle = document.getElementById("voxel-day-btn");
  var resetBtn = document.getElementById("voxel-regen-btn");
  var paletteBtns = document.querySelectorAll(".block-btn[data-block]");

  var BLOCKS = {
    grass: { top: "#4E8A52", left: "#3D6C41", right: "#2D5231", sideTop: "#6F533D" },
    stone: { top: "#7A827C", left: "#5E6660", right: "#484F4A" },
    emerald: { top: "#279960", left: "#1B7548", right: "#135535" },
    wood: { top: "#8E6942", left: "#6D4F31", right: "#523B24" },
    leaf: { top: "#3A7243", left: "#2C5934", right: "#204326" },
    lantern: { top: "#D99F49", left: "#B8752F", right: "#8C541F" },
    water: { top: "#357699", left: "#295D7A", right: "#1E465C" }
  };

  var GRID = 7;
  var world = new Map();
  var seed = 4821;
  var yaw = Math.PI * 0.25;
  var targetYaw = yaw;
  var pitch = 0.62;
  var zoom = 1;
  var isDusk = false;
  var activeTool = "break";
  var dragging = false;
  var movedDist = 0;
  var lastX = 0;
  var lastY = 0;
  var lastDrawnFaces = [];
  var hoveredKey = null;

  var frameCount = 0;
  var lastFpsTime = performance.now();

  function keyOf(x, y, z) {
    return x + "," + y + "," + z;
  }

  function parseKey(k) {
    var p = k.split(",");
    return [Number(p[0]), Number(p[1]), Number(p[2])];
  }

  function rngFactory(s) {
    var st = s >>> 0;
    return function () {
      st = (1664525 * st + 1013904223) >>> 0;
      return st / 4294967296;
    };
  }

  function generateWorld(newSeed) {
    seed = newSeed;
    world.clear();
    var rand = rngFactory(seed);

    for (var x = 0; x < GRID; x++) {
      for (var z = 0; z < GRID; z++) {
        var distCenter = Math.hypot(x - 3, z - 3);
        var h = 2;
        if (distCenter < 1.8) h = 3;
        else if (distCenter > 3.6 && rand() > 0.35) h = 1;
        if (rand() > 0.72 && distCenter < 2.8) h += 1;

        for (var y = 0; y < h; y++) {
          var t = "stone";
          if (y === h - 1) {
            t = h === 1 && rand() > 0.45 ? "water" : "grass";
          } else if (y === 1 && rand() > 0.8) {
            t = "emerald";
          }
          world.set(keyOf(x, y, z), t);
        }
      }
    }

    var tx = 2 + Math.floor(rand() * 3);
    var tz = 2 + Math.floor(rand() * 3);
    var topY = 0;
    for (var yy = 0; yy < 8; yy++) {
      if (world.has(keyOf(tx, yy, tz))) topY = yy + 1;
    }
    world.set(keyOf(tx, topY - 1, tz), "grass");
    world.set(keyOf(tx, topY, tz), "wood");
    world.set(keyOf(tx, topY + 1, tz), "wood");
    world.set(keyOf(tx, topY + 2, tz), "wood");

    for (var lx = -1; lx <= 1; lx++) {
      for (var lz = -1; lz <= 1; lz++) {
        if (lx === 0 && lz === 0) continue;
        if (tx + lx >= 0 && tx + lx < GRID && tz + lz >= 0 && tz + lz < GRID) {
          world.set(keyOf(tx + lx, topY + 2, tz + lz), "leaf");
        }
      }
    }
    world.set(keyOf(tx, topY + 3, tz), "leaf");
    world.set(keyOf(tx + 1 <= 6 ? tx + 1 : tx - 1, topY, tz), "lantern");

    updateHud();
  }

  function updateHud() {
    if (hudSeed) hudSeed.textContent = "СИД #" + seed;
    if (hudBlocks) hudBlocks.textContent = "БЛОКОВ: " + world.size;
  }

  function adjustHex(hex, mult) {
    var num = parseInt(hex.slice(1), 16);
    var r = Math.max(0, Math.min(255, Math.round(((num >> 16) & 255) * mult)));
    var g = Math.max(0, Math.min(255, Math.round(((num >> 8) & 255) * mult)));
    var b = Math.max(0, Math.min(255, Math.round((num & 255) * mult)));
    return "rgb(" + r + "," + g + "," + b + ")";
  }

  function resize() {
    var rect = canvas.parentElement.getBoundingClientRect();
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(300, Math.floor(rect.width * dpr));
    canvas.height = Math.max(300, Math.floor(rect.height * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  function project(x, y, z, w, h, scale) {
    var cx = x - GRID * 0.5 + 0.5;
    var cy = y - 1.5;
    var cz = z - GRID * 0.5 + 0.5;

    var cosY = Math.cos(yaw);
    var sinY = Math.sin(yaw);
    var rx = cx * cosY - cz * sinY;
    var rz = cx * sinY + cz * cosY;

    var cosP = Math.cos(pitch);
    var sinP = Math.sin(pitch);
    var ry = cy * cosP - rz * sinP;
    var depth = cy * sinP + rz * cosP;

    return {
      x: w * 0.5 + rx * scale,
      y: h * 0.62 - ry * scale,
      d: depth
    };
  }

  function drawFace(pts, color, strokeColor) {
    ctx.beginPath();
    ctx.moveTo(pts[0].x, pts[0].y);
    for (var i = 1; i < pts.length; i++) {
      ctx.lineTo(pts[i].x, pts[i].y);
    }
    ctx.closePath();
    ctx.fillStyle = color;
    ctx.fill();
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 1;
    ctx.stroke();
  }

  function pointInPoly(px, py, pts) {
    var inside = false;
    for (var i = 0, j = pts.length - 1; i < pts.length; j = i++) {
      var xi = pts[i].x, yi = pts[i].y;
      var xj = pts[j].x, yj = pts[j].y;
      var intersect = yi > py !== yj > py && px < ((xj - xi) * (py - yi)) / (yj - yi + 1e-9) + xi;
      if (intersect) inside = !inside;
    }
    return inside;
  }

  function render() {
    var rect = canvas.parentElement.getBoundingClientRect();
    var w = rect.width;
    var h = rect.height;
    var isParchment = document.documentElement.getAttribute("data-theme") === "parchment";

    var bg = isDusk
      ? "#121614"
      : isParchment
        ? "#DFD8C8"
        : "#161B18";
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    ctx.strokeStyle = isDusk ? "#222925" : isParchment ? "#C8C0AD" : "#252D28";
    ctx.lineWidth = 1;
    var step = 44;
    for (var gx = 0; gx < w; gx += step) {
      ctx.beginPath();
      ctx.moveTo(gx, 0);
      ctx.lineTo(gx, h);
      ctx.stroke();
    }
    for (var gy = 0; gy < h; gy += step) {
      ctx.beginPath();
      ctx.moveTo(0, gy);
      ctx.lineTo(w, gy);
      ctx.stroke();
    }

    var scale = Math.min(w, h) * 0.088 * zoom;
    yaw += (targetYaw - yaw) * 0.14;

    var faces = [];
    var dirs = [
      { n: [0, 1, 0], c: [[0, 1, 0], [1, 1, 0], [1, 1, 1], [0, 1, 1]], shade: "top" },
      { n: [0, -1, 0], c: [[0, 0, 0], [0, 0, 1], [1, 0, 1], [1, 0, 0]], shade: "right" },
      { n: [1, 0, 0], c: [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]], shade: "right" },
      { n: [-1, 0, 0], c: [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]], shade: "left" },
      { n: [0, 0, 1], c: [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]], shade: "left" },
      { n: [0, 0, -1], c: [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]], shade: "right" }
    ];

    var cosY = Math.cos(yaw);
    var sinY = Math.sin(yaw);
    var cosP = Math.cos(pitch);
    var sinP = Math.sin(pitch);

    var lightMult = isDusk ? 0.68 : 1.02;
    var strokeBase = isDusk ? "rgba(0,0,0,0.48)" : "rgba(12,16,13,0.28)";

    world.forEach(function (type, key) {
      var coords = parseKey(key);
      var bx = coords[0];
      var by = coords[1];
      var bz = coords[2];
      var pal = BLOCKS[type] || BLOCKS.stone;

      for (var d = 0; d < dirs.length; d++) {
        var dir = dirs[d];
        var nx = bx + dir.n[0];
        var ny = by + dir.n[1];
        var nz = bz + dir.n[2];
        if (world.has(keyOf(nx, ny, nz))) continue;

        var rnx = dir.n[0] * cosY - dir.n[2] * sinY;
        var rnz = dir.n[0] * sinY + dir.n[2] * cosY;
        var facing = dir.n[1] * sinP + rnz * cosP;
        if (facing <= 0.001) continue;

        var pts = [];
        var depthSum = 0;
        for (var c = 0; c < 4; c++) {
          var v = dir.c[c];
          var p = project(bx + v[0] - 0.5, by + v[1] - 0.5, bz + v[2] - 0.5, w, h, scale);
          pts.push(p);
          depthSum += p.d;
        }

        var col = pal[dir.shade];
        if (dir.shade === "left" || dir.shade === "right") {
          col = rnx > 0 ? pal.right : pal.left;
        }
        if (type === "lantern") {
          col = adjustHex(col, isDusk ? 1.28 : 1.0);
        } else {
          col = adjustHex(col, lightMult);
        }

        faces.push({
          key: key,
          normal: dir.n,
          pts: pts,
          depth: depthSum * 0.25,
          color: col,
          isHovered: hoveredKey === key
        });
      }
    });

    faces.sort(function (a, b) {
      return a.depth - b.depth;
    });

    for (var i = 0; i < faces.length; i++) {
      var f = faces[i];
      drawFace(f.pts, f.color, f.isHovered ? "#EAE4D7" : strokeBase);
    }

    lastDrawnFaces = faces;

    frameCount++;
    var now = performance.now();
    if (now - lastFpsTime >= 600) {
      if (hudFps) {
        hudFps.textContent = Math.round((frameCount * 1000) / (now - lastFpsTime)) + " FPS";
      }
      frameCount = 0;
      lastFpsTime = now;
    }

    requestAnimationFrame(render);
  }

  function pickFace(clientX, clientY) {
    var rect = canvas.getBoundingClientRect();
    var px = clientX - rect.left;
    var py = clientY - rect.top;
    for (var i = lastDrawnFaces.length - 1; i >= 0; i--) {
      if (pointInPoly(px, py, lastDrawnFaces[i].pts)) {
        return lastDrawnFaces[i];
      }
    }
    return null;
  }

  canvas.addEventListener("pointerdown", function (e) {
    dragging = true;
    movedDist = 0;
    lastX = e.clientX;
    lastY = e.clientY;
    canvas.setPointerCapture(e.pointerId);
  });

  canvas.addEventListener("pointermove", function (e) {
    if (dragging) {
      var dx = e.clientX - lastX;
      var dy = e.clientY - lastY;
      movedDist += Math.hypot(dx, dy);
      targetYaw -= dx * 0.008;
      pitch = Math.max(0.28, Math.min(1.05, pitch + dy * 0.004));
      lastX = e.clientX;
      lastY = e.clientY;
    } else {
      var face = pickFace(e.clientX, e.clientY);
      hoveredKey = face ? face.key : null;
    }
  });

  canvas.addEventListener("pointerup", function (e) {
    dragging = false;
    if (movedDist < 6) {
      var face = pickFace(e.clientX, e.clientY);
      if (face) {
        if (activeTool === "break" && !e.shiftKey) {
          if (world.size > 12) world.delete(face.key);
        } else {
          var placeType = activeTool === "break" ? "emerald" : activeTool;
          var p = parseKey(face.key);
          var nx = p[0] + face.normal[0];
          var ny = p[1] + face.normal[1];
          var nz = p[2] + face.normal[2];
          if (nx >= 0 && nx < GRID && nz >= 0 && nz < GRID && ny >= 0 && ny < 8) {
            world.set(keyOf(nx, ny, nz), placeType);
          }
        }
        updateHud();
      }
    }
  });

  canvas.addEventListener("pointerleave", function () {
    hoveredKey = null;
  });

  canvas.addEventListener(
    "wheel",
    function (e) {
      e.preventDefault();
      zoom = Math.max(0.7, Math.min(1.45, zoom - e.deltaY * 0.0008));
    },
    { passive: false }
  );

  paletteBtns.forEach(function (btn) {
    btn.addEventListener("click", function () {
      activeTool = btn.getAttribute("data-block");
      paletteBtns.forEach(function (b) {
        b.classList.toggle("active", b === btn);
      });
    });
  });

  if (dayToggle) {
    dayToggle.addEventListener("click", function () {
      isDusk = !isDusk;
      dayToggle.textContent = isDusk ? "ДЕНЬ" : "СУМЕРКИ";
    });
  }

  if (resetBtn) {
    resetBtn.addEventListener("click", function () {
      generateWorld(1000 + Math.floor(Math.random() * 8999));
    });
  }

  window.addEventListener("resize", resize);
  resize();
  generateWorld(seed);
  render();
})();
