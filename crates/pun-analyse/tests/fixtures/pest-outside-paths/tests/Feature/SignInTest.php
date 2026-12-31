<?php

it('signs in', function (): void {
    $this->signIn();
    $this->signUp();
    \PHPStan\dumpType($this);
    \PHPStan\dumpType($this->signOut());
});
