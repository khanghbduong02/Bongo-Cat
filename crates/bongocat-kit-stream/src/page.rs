//! The transparent browser-source page served at `/`.
//!
//! The page is fully self-contained: no fonts, scripts or styles come from
//! the network. It polls `/revision` while it is open and only downloads a new
//! `/frame.png` when the revision changes, so an idle cat costs one tiny
//! request per poll and a pressed key shows up within a poll interval. A
//! cleared picture hides the image instead of leaving a stale frame on
//! screen.

pub(crate) const PAGE_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>BongoCat overlay</title>
<style>
html, body {
  margin: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  background: transparent;
  overflow: hidden;
}
#frame {
  position: fixed;
  inset: 0;
  display: block;
  width: 100vw;
  height: 100vh;
  object-fit: contain;
  visibility: hidden;
  pointer-events: none;
  user-select: none;
}
</style>
</head>
<body>
<img id="frame" alt="">
<script>
(function () {
  var img = document.getElementById('frame');
  var lastRevision = null;
  var currentUrl = null;
  var polling = false;
  var pollIntervalMs = 60;

  function hideFrame() {
    img.style.visibility = 'hidden';
    img.removeAttribute('src');
    if (currentUrl) {
      URL.revokeObjectURL(currentUrl);
      currentUrl = null;
    }
  }

  function showFrame(blob) {
    var url = URL.createObjectURL(blob);
    img.src = url;
    img.style.visibility = 'visible';
    if (currentUrl) {
      URL.revokeObjectURL(currentUrl);
    }
    currentUrl = url;
  }

  function poll() {
    if (polling) {
      return;
    }
    polling = true;
    fetch('/revision', { cache: 'no-store' })
      .then(function (response) {
        if (!response.ok) {
          throw new Error('revision unavailable');
        }
        return response.text();
      })
      .then(function (text) {
        var revision = text.trim();
        if (revision === '' || revision === lastRevision) {
          return;
        }
        lastRevision = revision;
        return fetch('/frame.png?rev=' + encodeURIComponent(revision), { cache: 'no-store' })
          .then(function (response) {
            if (response.status === 404) {
              hideFrame();
              return;
            }
            if (!response.ok) {
              throw new Error('frame unavailable');
            }
            return response.blob().then(showFrame);
          });
      })
      .catch(function () {
        lastRevision = null;
      })
      .then(function () {
        polling = false;
      });
  }

  setInterval(poll, pollIntervalMs);
  poll();
})();
</script>
</body>
</html>
"#;
