<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class HostController extends Controller
{
    public function update(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function destroyCredential(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function destroyStation(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
