/* lcn_NS_bridge_probe.c: the C side of the lcn_NS_bridge layout probe, rendered by logos-sdk-gen.
   It prints each size, alignment, offset and case value of lcn_NS_bridge_types.h. Do not edit. */
#include <stdalign.h>
#include <stddef.h>
#include <stdio.h>

#include "lcn_NS_bridge_types.h"

int main(void) {
    printf("typedef %s %zu %zu\n", "logos_tstr_size_1_128_t", sizeof(logos_tstr_size_1_128_t), alignof(logos_tstr_size_1_128_t));
    printf("typedef %s %zu %zu\n", "logos_tstr_size_1_64_t", sizeof(logos_tstr_size_1_64_t), alignof(logos_tstr_size_1_64_t));
    printf("struct %s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Events_LI_t", sizeof(logos_lcn_NS_bridge_Binding_Events_LI_t), alignof(logos_lcn_NS_bridge_Binding_Events_LI_t));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Events_LI_t", "data", offsetof(logos_lcn_NS_bridge_Binding_Events_LI_t, data), sizeof(((logos_lcn_NS_bridge_Binding_Events_LI_t *)0)->data));
    printf("struct %s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Methods_LI_t", sizeof(logos_lcn_NS_bridge_Binding_Methods_LI_t), alignof(logos_lcn_NS_bridge_Binding_Methods_LI_t));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Methods_LI_t", "data", offsetof(logos_lcn_NS_bridge_Binding_Methods_LI_t, data), sizeof(((logos_lcn_NS_bridge_Binding_Methods_LI_t *)0)->data));
    printf("typedef %s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Reach_KIND_t", sizeof(logos_lcn_NS_bridge_Binding_Reach_KIND_t), alignof(logos_lcn_NS_bridge_Binding_Reach_KIND_t));
    printf("case %s %u\n", "LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Facade", (unsigned)(LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Facade));
    printf("case %s %u\n", "LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Local", (unsigned)(LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Local));
    printf("case %s %u\n", "LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Open_admission", (unsigned)(LOGOS_ARM_lcn_NS_bridge_Binding_Reach_CASE_Open_admission));
    printf("struct %s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Reach_t", sizeof(logos_lcn_NS_bridge_Binding_Reach_t), alignof(logos_lcn_NS_bridge_Binding_Reach_t));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_Reach_t", "kind", offsetof(logos_lcn_NS_bridge_Binding_Reach_t, kind), sizeof(((logos_lcn_NS_bridge_Binding_Reach_t *)0)->kind));
    printf("struct %s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", sizeof(logos_lcn_NS_bridge_Binding_t), alignof(logos_lcn_NS_bridge_Binding_t));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "alias", offsetof(logos_lcn_NS_bridge_Binding_t, alias), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->alias));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "contract", offsetof(logos_lcn_NS_bridge_Binding_t, contract), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->contract));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "events", offsetof(logos_lcn_NS_bridge_Binding_t, events), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->events));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "events_count", offsetof(logos_lcn_NS_bridge_Binding_t, events_count), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->events_count));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "methods", offsetof(logos_lcn_NS_bridge_Binding_t, methods), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->methods));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "methods_count", offsetof(logos_lcn_NS_bridge_Binding_t, methods_count), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->methods_count));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Binding_t", "reach", offsetof(logos_lcn_NS_bridge_Binding_t, reach), sizeof(((logos_lcn_NS_bridge_Binding_t *)0)->reach));
    printf("struct %s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", sizeof(logos_lcn_NS_bridge_Bridge_t), alignof(logos_lcn_NS_bridge_Bridge_t));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "bindings", offsetof(logos_lcn_NS_bridge_Bridge_t, bindings), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->bindings));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "bindings_count", offsetof(logos_lcn_NS_bridge_Bridge_t, bindings_count), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->bindings_count));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "format", offsetof(logos_lcn_NS_bridge_Bridge_t, format), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->format));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "module", offsetof(logos_lcn_NS_bridge_Bridge_t, module), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->module));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "runtime_control", offsetof(logos_lcn_NS_bridge_Bridge_t, runtime_control), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->runtime_control));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "runtime_control_count", offsetof(logos_lcn_NS_bridge_Bridge_t, runtime_control_count), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->runtime_control_count));
    printf("member %s.%s %zu %zu\n", "logos_lcn_NS_bridge_Bridge_t", "version", offsetof(logos_lcn_NS_bridge_Bridge_t, version), sizeof(((logos_lcn_NS_bridge_Bridge_t *)0)->version));
    return 0;
}
