.section .bss
.balign 8
hc__heap_lock: .zero 8
hc__heap_next: .zero 8
hc__heap_end: .zero 8
hc__heap_free: .zero 96
.text
hc__lock:
    mov eax, 1
    xchg qword ptr [rip + hc__heap_lock], rax
    test rax, rax
    jz .Lhl_done
    pause
    jmp hc__lock
.Lhl_done:
    ret
hc__map:
    mov eax, 9
    xor edi, edi
    mov edx, 3
    mov r10d, 34
    mov r8, -1
    xor r9d, r9d
    syscall
    cmp rax, -4095
    jb .Lhm_done
    xor eax, eax
.Lhm_done:
    ret
hc__alloc:
    mov rax, 0x400000000000
    cmp rdi, rax
    jae .Lha_none
    push rdi
    lea rsi, [rdi + 16]
    cmp rsi, 65536
    ja .Lha_large
    mov edx, 32
    xor ecx, ecx
.Lha_class:
    cmp rdx, rsi
    jae .Lha_small
    add rdx, rdx
    add rcx, 8
    jmp .Lha_class
.Lha_small:
    call hc__lock
    lea r8, [rip + hc__heap_free]
    add r8, rcx
    mov rax, [r8]
    test rax, rax
    jz .Lha_cut
    mov r9, [rax]
    mov [r8], r9
    mov r8, rax
    mov rdi, rax
    mov rcx, rdx
    sub rcx, 16
    xor eax, eax
    rep stosb
    mov rax, r8
    jmp .Lha_unlock
.Lha_cut:
    mov rax, [rip + hc__heap_next]
    lea r8, [rax + rdx]
    cmp r8, [rip + hc__heap_end]
    jbe .Lha_take
    push rdx
    mov esi, 1048576
    call hc__map
    pop rdx
    test rax, rax
    jz .Lha_unlock
    lea r8, [rax + 1048576]
    mov [rip + hc__heap_end], r8
    lea r8, [rax + rdx]
.Lha_take:
    mov [rip + hc__heap_next], r8
    mov [rax], rdx
    add rax, 16
.Lha_unlock:
    mov qword ptr [rip + hc__heap_lock], 0
    pop rdi
    test rax, rax
    jz .Lha_none
    mov [rax - 8], rdi
    ret
.Lha_large:
    add rsi, 4095
    and rsi, -4096
    push rsi
    call hc__map
    pop rsi
    pop rdi
    test rax, rax
    jz .Lha_none
    mov [rax], rsi
    mov [rax + 8], rdi
    add rax, 16
    ret
.Lha_none:
    xor eax, eax
    ret
hc__free:
    test rdi, rdi
    jz .Lhf_ret
    call hc__lock
    cmp qword ptr [rdi - 8], -1
    je .Lhf_unlock
    mov qword ptr [rdi - 8], -1
    mov rsi, [rdi - 16]
    cmp rsi, 65536
    ja .Lhf_large
    mov edx, 32
    lea r8, [rip + hc__heap_free]
.Lhf_class:
    cmp rdx, rsi
    jae .Lhf_push
    add rdx, rdx
    add r8, 8
    jmp .Lhf_class
.Lhf_push:
    mov rax, [r8]
    mov [rdi], rax
    mov [r8], rdi
    jmp .Lhf_unlock
.Lhf_large:
    sub rdi, 16
    mov eax, 11
    syscall
.Lhf_unlock:
    mov qword ptr [rip + hc__heap_lock], 0
.Lhf_ret:
    ret
hc__msize:
    mov rax, [rdi - 8]
    ret
