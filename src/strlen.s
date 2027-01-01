mov rcx, [rsp + 8]
xor eax, eax
test rcx, rcx
jz .Lnt_len_done
mov rdx, rcx
and rdx, -16
and ecx, 15
xorps xmm1, xmm1
movdqu xmm0, [rdx]
pcmpeqb xmm0, xmm1
pmovmskb eax, xmm0
shr eax, cl
test eax, eax
jnz .Lnt_len_first
.Lnt_len_loop:
add rdx, 16
movdqu xmm0, [rdx]
pcmpeqb xmm0, xmm1
pmovmskb eax, xmm0
test eax, eax
jz .Lnt_len_loop
bsf eax, eax
add rax, rdx
sub rax, [rsp + 8]
ret 8
.Lnt_len_first:
bsf eax, eax
.Lnt_len_done:
ret 8
