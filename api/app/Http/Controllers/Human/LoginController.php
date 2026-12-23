<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class LoginController extends Controller
{
    public function show(Request $request, string $user_code)
    {
        abort(501, 'Esto todavía no está disponible.');
    }

    public function update(Request $request, string $user_code)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
