package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class KeepAlivePacket extends Packet {
    public void handle(PacketListener listener) {
    }

    public void read(DataInputStream dis) throws IOException {
    }

    public void write(DataOutputStream dos) throws IOException {
    }

    public int getEstimatedSize() {
        return 0;
    }
}
