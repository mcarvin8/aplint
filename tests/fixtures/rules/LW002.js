import { gql, graphql } from 'lightning/uiGraphQLApi'; // expect: LW002
import { refreshGraphQL as refresh } from 'lightning/uiGraphQLApi'; // expect: LW002, LW002
import * as legacy from 'lightning/uiGraphQLApi'; // expect: LW002
import 'lightning/uiGraphQLApi'; // expect: LW002
import { graphql as refreshGraphQL } from 'lightning/uiGraphQLApi'; // expect: LW002
import { graphql as current } from 'lightning/graphql';
import 'lightning/uiGraphQLApiExtra';
export { gql } from 'lightning/uiGraphQLApi';
const lazy = import('lightning/uiGraphQLApi');
