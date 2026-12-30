({
    fail: function(message) {
        $A.error(message); // expect: AU004
        report($A[error]('failed')); // expect: AU004
        other.error(message);
        $A['error'](message);
        $A.log(message);
        var handler = $A.error;
        throw new Error(message);
    }
})
