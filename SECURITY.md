# Security

## What is covered

`csp-format`, `csp-assets`, `cspf` and the Python package read files that may
come from anyone. A file that makes them do any of this is a security bug:

- end the process (a panic, or a request for memory the file has no business
  making), or run without end;
- read or write outside the paths the caller gave (for example a page link
  in a `.cmc`);
- in the Python package, raise anything but `CspFormatError`.

Drawing or decoding a file takes memory in proportion to the canvas it
declares. A program that takes files from strangers should look at the
canvas size first and set its own limits.

The fixes go into the newest release; older ones are not patched.

## Reporting

Please do not open a public issue. Use
[Report a vulnerability](https://github.com/nanikasheila/csp-format/security/advisories/new)
on GitHub. A small file made for the purpose is the best report; please do
not send artwork.

---

脆弱性は公開の Issue ではなく、上の「Report a vulnerability」から日本語でも報告できます。
再現用のファイルは、作品ではなく、そのために作った小さなものにしてください。
