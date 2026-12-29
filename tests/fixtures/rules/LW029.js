import { graphql, graphql as query } from 'lightning/graphql';
class Panel {
    @wire(graphql) // expect: LW029
    result({ data, error }) {}
    @wire(graphql) correct({ data, errors }) {}
    @wire(graphql) renamed({ error: problem }) {}
    @wire(graphql) alias({ errors: error }) {} // expect: LW029
    @wire(graphql) plain(result) {}
    @wire(query) other({ error }) {}
    @other(x, graphql) handler(x, { error }) {} // expect: LW029
    @wire(graphql) first({ data }, { error }) {}
}
