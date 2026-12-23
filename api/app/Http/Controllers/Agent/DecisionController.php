<?php

namespace App\Http\Controllers\Agent;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class DecisionController extends Controller
{
    public function store(Request $request)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function answers(Request $request)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function applied(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
