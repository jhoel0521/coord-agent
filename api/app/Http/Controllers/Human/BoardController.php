<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class BoardController extends Controller
{
    public function show(Request $request)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
