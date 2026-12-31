# Instala coord en ~\.coord\bin (Windows). Sin acentos: PowerShell 5.1 los lee mal.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $version = 'v0.3.0'
    $base = "https://github.com/jhoel0521/coord-agent/releases/download/$version"
    $asset = 'coord-windows-x86_64.exe'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $tmp | Out-Null

    try {
        foreach ($name in $asset, 'SHA256SUMS') {
            try {
                Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile (Join-Path $tmp $name)
            } catch {
                throw "No se instalo: no se pudo descargar $name. Revise su conexion y vuelva a intentarlo."
            }
        }

        $expected = $null
        foreach ($line in Get-Content (Join-Path $tmp 'SHA256SUMS')) {
            $parts = $line -split '\s+'
            if ($parts.Count -ge 2 -and $parts[1].TrimStart('*') -eq $asset) { $expected = $parts[0] }
        }
        $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $tmp $asset)).Hash
        if (-not $expected -or $expected -ne $actual) {
            throw 'No se instalo: el archivo descargado no coincide con su suma de comprobacion. Vuelva a intentarlo mas tarde.'
        }

        $bin = Join-Path $env:USERPROFILE '.coord\bin'
        New-Item -ItemType Directory -Force -Path $bin | Out-Null
        $exe = Join-Path $bin 'coord.exe'
        # Windows deja cambiar el nombre de un programa en uso, pero no reemplazarlo.
        Remove-Item -Force (Join-Path $bin 'coord.viejo-*.exe') -ErrorAction SilentlyContinue
        $old = $null
        try {
            if (Test-Path $exe) {
                $old = Join-Path $bin "coord.viejo-$([IO.Path]::GetRandomFileName()).exe"
                Move-Item -Force $exe $old
            }
            Move-Item -Force (Join-Path $tmp $asset) $exe
        } catch {
            if ($old -and (Test-Path $old) -and -not (Test-Path $exe)) { Move-Item -Force $old $exe }
            throw "No se instalo: no se pudo reemplazar $exe. Cierre los agentes que lo usan y vuelva a intentarlo."
        }
        if ($old) { Remove-Item -Force $old -ErrorAction SilentlyContinue }

        & $exe skill install
        if ($LASTEXITCODE -ne 0) {
            throw "coord quedo en $bin, pero no se pudo copiar la skill. Corra: $exe skill install"
        }
        Write-Host "Listo: coord quedo en $exe"
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}
