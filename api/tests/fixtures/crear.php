<?php

// Rehace php.sqlite con el PHP real, desde una COPIA de api/ (nunca en api/):
//   : > ruta/php.sqlite
//   DB_DATABASE=ruta/php.sqlite php artisan migrate --force
//   DB_DATABASE=ruta/php.sqlite php crear.php
// Todos los datos son inventados.

use App\Coord\Settings;
use App\Models\Decision;
use App\Models\Host;
use App\Models\LoginRequest;
use App\Models\PushSubscription;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\DB;

require getcwd().'/vendor/autoload.php';
$app = require getcwd().'/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

CarbonImmutable::setTestNow('2026-12-23 12:00:00.123456');
\Carbon\Carbon::setTestNow('2026-12-23 12:00:00.123456');

$host = Host::create(['machine_id' => 'maquina-1', 'name' => 'PC-1', 'os' => 'Windows', 'ram_total_mb' => 16384,
    'ram_free_mb' => 8000, 'cpu_threads' => 8, 'cpu_pct' => 5.0, 'temp_c' => 40.5, 'seen_at' => now()]);
Host::create(['machine_id' => 'maquina-2', 'name' => 'PC-2']);
$host->credentials()->create(['tool' => 'claude-code', 'profile' => 'trabajo', 'token_hash' => hash('sha256', 'tok'), 'last_used_at' => now()]);
LoginRequest::create(['device_code_hash' => hash('sha256', 'codigo'), 'user_code' => 'BCDF-2345', 'machine_id' => 'maquina-3',
    'host_name' => 'PC-3', 'os' => 'linux', 'tool' => 'codex', 'expires_at' => now()->addMinutes(10)]);
$station = $host->stations()->create(['root' => '/demo-app', 'section' => 'api', 'project' => 'demo-app', 'goal' => 'Publicar',
    'tool' => 'claude-code', 'session' => 's1', 'done' => 2, 'total' => 5, 'note' => "Una línea\ny otra", 'reported_at' => now(), 'seen_at' => now()]);
$station->cards()->create(['key' => 'pagos', 'col' => 'doing', 'title' => 'Cobro con tarjeta', 'important' => true,
    'summary' => 'Falta probar el rechazo.', 'ref' => 'https://tablero.example/issue/12', 'position' => 0]);
$station->cards()->create(['key' => 'vieja', 'col' => 'done', 'title' => 'Instalación', 'position' => 1, 'read_at' => now()]);

$options = [['label' => 'Sí, ahora', 'detail' => 'Por /ruta', 'recommended' => true], ['label' => 'No', 'detail' => null, 'recommended' => false]];
$station->decisions()->create(['key' => 'abierta', 'question' => '¿Publicamos?', 'options' => $options, 'urgent' => true]);
$station->decisions()->create(['key' => 'respondida', 'question' => '¿Qué color?', 'options' => [], 'answer' => 'Azul', 'answered_at' => now()]);
Decision::create(['station_id' => $station->id, 'key' => 'aplicada', 'question' => '¿Listo?', 'options' => [], 'answer' => 'Sí',
    'answered_at' => now()->subDays(2), 'result' => 'Hecho', 'applied_at' => now()->subDays(2)]);

// Vencidas y vigentes del mismo día, a minutos de las 12:00, y una de ayer.
foreach (['ayer' => '2026-12-22 23:00:00', 'vencida' => '2026-12-23 11:59:00', 'justa' => '2026-12-23 12:00:00',
    'vigente' => '2026-12-23 12:01:00'] as $label => $expires) {
    $host->leases()->create(['station_id' => $station->id, 'label' => $label, 'ram_mb' => 512, 'status' => 'running',
        'ttl_seconds' => 90, 'expires_at' => $expires, 'queued_at' => now(), 'started_at' => now()]);
}
$host->leases()->create(['station_id' => $station->id, 'label' => 'cortada', 'ram_mb' => 512, 'status' => 'killed', 'exit_code' => -4294967295,
    'ttl_seconds' => 90, 'expires_at' => now(), 'ended_at' => now()]);

PushSubscription::create(['endpoint' => 'https://fcm.googleapis.com/fcm/send/inventado', 'p256dh' => 'p', 'auth' => 'a']);
Settings::put(['mode' => 'away', 'quiet_from' => '23:00', 'digest_due' => true]);
DB::table('person_sessions')->insert(['id_hash' => hash('sha256', 'entrada'), 'last_used_at' => now()]);

// Todo dentro del archivo, sin -wal aparte.
DB::statement('PRAGMA wal_checkpoint(TRUNCATE)');
DB::statement('PRAGMA journal_mode=DELETE');
echo "listo\n";
