/* What Microsoft's compiler lacks; included before every file there. */
#if defined(_MSC_VER) && !defined(__clang__)
static __inline int __builtin_parity(unsigned v)
{
    v ^= v >> 16; v ^= v >> 8; v ^= v >> 4;
    return (0x6996 >> (v & 15)) & 1;
}
#endif
