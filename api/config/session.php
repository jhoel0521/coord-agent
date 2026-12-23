<?php

return [
    'driver' => env('SESSION_DRIVER', 'cookie'),
    'lifetime' => 60 * 24 * 30,
    'expire_on_close' => false,
    'encrypt' => true,
    'cookie' => 'coord_session',
    'path' => '/',
    'domain' => null,
    'secure' => str_starts_with((string) env('APP_URL'), 'https'),
    'http_only' => true,
    'same_site' => 'lax',
    'serialization' => 'json',
    'lottery' => [2, 100],
    'files' => storage_path('framework/sessions'),
];
