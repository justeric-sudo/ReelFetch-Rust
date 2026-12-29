# Local developer tests

In the idle GUI, close other dialogs and press **Ctrl+Shift+F8**. Use **Run again** to refresh, **Copy report** to copy the displayed results or Escape to close. To check window recovery, minimize and restore the window before opening the report. Switching browser tabs can also trigger the visibility indicator.

At the terminal main prompt, type **dev** and press Enter. For a standalone report run **ReelFetch-terminal.exe --dev-test**. The standalone command initializes portable folders and skips normal startup checks. Add --private before --dev-test to skip saved file checks.

The test creates a temporary file in data, reads it back and removes it. It checks the saved settings, queue and save location for readable JSON of the expected type. Missing files on a new installation are normal. File checks skip private sessions, non-regular files and files over 8 MiB. A parse failure leaves the original file untouched.

Tool presence checks only inspect the tools folder. Use Check Tools to run the actual version probes. The report excludes personal paths, media addresses and history. It stays local unless you share it. There is no developer service, automatic upload or elevated permission.
