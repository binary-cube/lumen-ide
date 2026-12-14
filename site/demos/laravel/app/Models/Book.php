<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class Book extends Model
{
    protected $fillable = ['title', 'author', 'pages'];

    public function borrow(User $reader): void
    {
        $this->update(['borrowed_by' => $reader->id]);
    }
}
