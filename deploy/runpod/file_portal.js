"use strict";
const byId = id => document.getElementById(id);
const status = byId("status");
async function refresh() {
  const message = byId("listing-status"), list = byId("files");
  message.textContent = "Loading…";
  try {
    const response = await fetch("/files/api/list", {cache:"no-store"});
    if (!response.ok) throw new Error("Output folder unavailable (" + response.status + ")");
    const result = await response.json();
    list.replaceChildren();
    for (const file of result.files) {
      const li = document.createElement("li"), a = document.createElement("a");
      a.href = "/files/api/download?path=" + encodeURIComponent(file.path);
      a.textContent = file.path;
      li.append(a, document.createTextNode(" · " + (file.bytes / 1048576).toFixed(1) + " MiB"));
      list.append(li);
    }
    message.textContent = result.truncated ? "Listing limited to the first 1000 media files / 5000 entries." : result.files.length + " media files";
  } catch (error) { list.replaceChildren(); message.textContent = String(error); }
}
byId("refresh").addEventListener("click", refresh);
byId("upload").addEventListener("click", async () => {
  const file = byId("file").files[0], button = byId("upload");
  if (!file || file.size === 0 || file.size > 2 * 1024 ** 3) {
    status.textContent = "Choose a non-empty media file up to 2 GiB."; return;
  }
  button.disabled = true; status.textContent = "Uploading…";
  try {
    const response = await fetch("/files/api/upload?name=" + encodeURIComponent(file.name), {
      method:"POST",headers:{"Content-Type":"application/octet-stream"},body:file
    });
    if (!response.ok) throw new Error("Upload rejected (" + response.status + ")");
    status.textContent = "Uploaded. Select the file in DEAS.";
  } catch (error) { status.textContent = String(error); }
  finally { button.disabled = false; }
});
refresh();
