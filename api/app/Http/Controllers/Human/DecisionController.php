<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class DecisionController extends Controller
{
    public function answer(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function destroy(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
