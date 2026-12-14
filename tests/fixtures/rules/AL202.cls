public class AL202 {
    public void camelCase() { }
    public void Pascal() { } // expect: AL202
    public void snake_case() { } // expect: AL202
    @IsTest static void it_does_things() { } // expect: AL202
    public AL202() { }
}
