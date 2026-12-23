<?php

namespace App\Http\Controllers\Agent;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class LeaseController extends Controller
{
    public function store(Request $request)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function beat(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function end(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
