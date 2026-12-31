#define GENESIS_STEPS 1
#include "genesis_steps.h"
#include <stdlib.h>
int genesis_steps_on(void)
{
    static int on = -1;
    if (on < 0) { const char *e = getenv("GENESIS_STEPS"); on = !(e && e[0] == '0'); }
    return on;
}
