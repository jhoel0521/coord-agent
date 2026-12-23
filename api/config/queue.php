<?php

return [
    // Sin procesos de fondo: lo que se encola corre en el mismo pedido.
    'default' => env('QUEUE_CONNECTION', 'sync'),
];
