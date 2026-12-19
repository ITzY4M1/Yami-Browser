(() => {
  if (window.top !== window || document.getElementById("__yami_browser_chrome")) return;

  const style = document.createElement("style");
  style.id = "__yami_browser_chrome_style";
  style.textContent = `
    #__yami_browser_chrome {
      position: fixed; inset: 0 0 auto 0; height: 62px; z-index: 2147483647;
      display: flex; align-items: center; gap: 9px; padding: 0 14px;
      box-sizing: border-box; background: #17171d; color: #e9e6f2;
      border-bottom: 1px solid #34313f; font: 13px "Segoe UI", sans-serif;
      box-shadow: 0 3px 16px rgba(0,0,0,.22);
    }
    #__yami_browser_chrome * { box-sizing: border-box; }
    #__yami_browser_chrome .brand { display:flex; align-items:center; gap:8px; min-width:132px; font-weight:650; letter-spacing:.2px; }
    #__yami_browser_chrome .moon { color:#a99bea; font-size:22px; line-height:1; }
    #__yami_browser_chrome button {
      width:32px; height:32px; border:0; border-radius:9px; color:#d8d3e7;
      background:transparent; cursor:pointer; font-size:17px;
    }
    #__yami_browser_chrome button:hover { background:#302d3b; }
    #__yami_browser_chrome input {
      flex:1; min-width:80px; height:36px; border:1px solid #393545; outline:none;
      border-radius:11px; padding:0 13px; color:#eeeaf7; background:#24222c;
      font:13px "Segoe UI",sans-serif;
    }
    #__yami_browser_chrome input:focus { border-color:#8f82cf; box-shadow:0 0 0 2px rgba(143,130,207,.16); }
    #__yami_browser_chrome .hint { color:#8e899d; font-size:11px; white-space:nowrap; }
    @media(max-width:700px) { #__yami_browser_chrome .brand { min-width:auto; } #__yami_browser_chrome .brand span:last-child, #__yami_browser_chrome .hint { display:none; } }
  `;
  document.documentElement.appendChild(style);

  const bar = document.createElement("div");
  bar.id = "__yami_browser_chrome";
  bar.innerHTML = `
    <div class="brand"><span class="moon">☾</span><span>Yami Browser</span></div>
    <button type="button" data-command="back" title="Back">‹</button>
    <button type="button" data-command="forward" title="Forward">›</button>
    <button type="button" data-command="reload" title="Reload">↻</button>
    <input id="__yami_address" aria-label="Address or search" spellcheck="false" autocomplete="off" placeholder="Search Google or enter address">
    <button type="button" data-command="home" title="Home">⌂</button>
    <span class="hint">YAMI</span>
  `;
  document.documentElement.appendChild(bar);

  const send = (command, value) => {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify({ command, value }));
    }
  };

  bar.querySelectorAll("button").forEach(button => {
    button.addEventListener("click", () => send(button.dataset.command));
  });

  const address = bar.querySelector("input");
  address.addEventListener("keydown", event => {
    if (event.key === "Enter") {
      send("navigate", address.value);
      address.blur();
    }
  });

  const spacer = document.createElement("div");
  spacer.style.cssText = "height:62px; pointer-events:none;";
  document.documentElement.insertBefore(spacer, document.documentElement.firstChild);
})();
