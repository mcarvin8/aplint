trigger AL106_dml on Account (after insert) { // expect: AL106
    insert new Contact(LastName = 'x');
}
