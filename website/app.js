// Small, dependency-free enhancements for the static download page:
// reads release.json for version/size/hash facts, wires the SHA-256 copy
// button, swaps each real cat animation for its still poster when the visitor
// asks for reduced motion, and keeps the footer year current. Without
// JavaScript the page still works with its built-in fallbacks.
(() => {
  "use strict";

  const formatBytes = (bytes) => {
    if (!Number.isFinite(bytes) || bytes <= 0) return "";
    const units = ["B", "KB", "MB", "GB"];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
      value /= 1024;
      unit += 1;
    }
    const digits = value >= 100 || unit === 0 ? 0 : 1;
    return `${value.toFixed(digits)} ${units[unit]}`;
  };

  let release = null;

  const copyText = async (text) => {
    if (navigator.clipboard && window.isSecureContext) {
      try {
        await navigator.clipboard.writeText(text);
        return true;
      } catch (_error) {
        // Fall through to the legacy path.
      }
    }
    const helper = document.createElement("textarea");
    helper.value = text;
    helper.setAttribute("readonly", "");
    helper.style.position = "fixed";
    helper.style.opacity = "0";
    document.body.appendChild(helper);
    helper.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch (_error) {
      ok = false;
    }
    helper.remove();
    return ok;
  };

  const applyRelease = (data) => {
    release = data;
    document.querySelectorAll("[data-release-version]").forEach((node) => {
      if (data.version) node.textContent = data.version;
    });
    const sizeText = formatBytes(data.size);
    if (sizeText) {
      document.querySelectorAll("[data-release-size]").forEach((node) => {
        node.textContent = sizeText;
      });
    }
    if (data.file) {
      document.querySelectorAll("[data-release-link]").forEach((link) => {
        link.setAttribute("href", data.file);
      });
    }
    if (data.sha256) {
      document.querySelectorAll("[data-release-sha]").forEach((node) => {
        node.textContent = data.sha256;
      });
      document.querySelectorAll("[data-release-hash]").forEach((node) => {
        node.hidden = false;
      });
    }
  };

  const loadRelease = async () => {
    try {
      const response = await fetch("release.json", { cache: "no-store" });
      if (!response.ok) return;
      const data = await response.json();
      if (data && typeof data === "object") applyRelease(data);
    } catch (_error) {
      // Keep the static fallbacks from the HTML.
    }
  };

  const wireCopyButton = () => {
    const button = document.querySelector("[data-copy-sha]");
    if (!button) return;
    const original = button.textContent;
    let timer = 0;
    button.addEventListener("click", async () => {
      if (!release || !release.sha256) return;
      const ok = await copyText(release.sha256);
      button.textContent = ok ? "Copied" : "Copy failed";
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        button.textContent = original;
      }, 1600);
    });
  };

  const setYear = () => {
    const year = String(new Date().getFullYear());
    document.querySelectorAll("[data-year]").forEach((node) => {
      node.textContent = year;
    });
  };

  const calmAnimations = () => {
    if (!window.matchMedia) return;
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    document.querySelectorAll("img[data-animated-cat]").forEach((image) => {
      const still = image.dataset.still;
      if (still) image.src = still;
    });
  };

  wireCopyButton();
  setYear();
  calmAnimations();
  loadRelease();
})();
