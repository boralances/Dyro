# Chronos Command

Local demo of an orbital dashboard, HTTP requests and persistent missions. The demo login supplies a sample identity. The mission endpoints accept requests without authentication. Keep this example on localhost.

Run from this folder with the Dyro compiler on PATH.

```powershell
New-Item -ItemType Directory -Force dist
dyro build -o dist/index.html
dyro build src/server.dyh --target native -o chronos_server.exe
.\chronos_server.exe
```

Open http://127.0.0.1:8795/ and launch a mission. The server writes chronos.sql in its working directory. Use a clean copy for experiments. Opening the HTML directly leaves the API offline. A failed launch retains your draft so you can retry.
