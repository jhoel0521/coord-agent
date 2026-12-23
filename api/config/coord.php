<?php

return [
    // Zona horaria de la persona: decide las horas de los reportes.
    'timezone' => env('COORD_TZ') ?: 'UTC',

    // Una sola cuenta humana: sin contraseña nadie entra, y cambiarla cierra las sesiones abiertas.
    'admin_user' => env('COORD_ADMIN_USER', 'admin'),
    'admin_password' => env('COORD_ADMIN_PASSWORD'),

    // Claves de los avisos push: { publicKey, privateKey }.
    'vapid_path' => env('COORD_VAPID_PATH', storage_path('app/vapid.json')),

    // Sin latido durante este tiempo, una reserva se da por muerta y su RAM vuelve a estar libre.
    'lease_seconds' => 90,
    'queue_seconds' => 45,

    // Con menos RAM libre que esto, la PC está a punto de colgarse.
    'critical_free_mb' => 1024,
];
