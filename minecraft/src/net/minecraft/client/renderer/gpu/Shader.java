package net.minecraft.client.renderer.gpu;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.FloatBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.lwjgl.opengl.GL46C;
import org.lwjgl.system.MemoryStack;

/**
 * A GLSL program built from files under {@code /shaders/} on the class path. A line {@code #include "name.glsl"}
 * pulls in {@code /shaders/include/name.glsl} (once per program), and defines given when loading go right after the
 * {@code #version} line, so one source can make several programs.
 */
public final class Shader {
    private static int current;
    private final String name;
    private final int program;
    private final Map<String, Integer> locations = new HashMap<>();
    // What RenderSystem last uploaded to this program, by the version of each piece of state.
    int modelViewVersion = -1;
    int projectionVersion = -1;
    int textureVersion = -1;
    int stateVersion = -1;

    private Shader(String name, int program) {
        this.name = name;
        this.program = program;
    }

    /**
     * Builds a program from a vertex shader, an optional geometry shader (null for none) and a fragment shader, each a
     * file name under {@code /shaders/}, with the given preprocessor defines ("NAME" or "NAME VALUE").
     */
    public static Shader load(String name, String vertex, String geometry, String fragment, String... defines) {
        int program = GL46C.glCreateProgram();
        int vs = compile(GL46C.GL_VERTEX_SHADER, vertex, defines);
        int gs = geometry != null ? compile(GL46C.GL_GEOMETRY_SHADER, geometry, defines) : 0;
        int fs = compile(GL46C.GL_FRAGMENT_SHADER, fragment, defines);
        GL46C.glAttachShader(program, vs);
        if (gs != 0) {
            GL46C.glAttachShader(program, gs);
        }

        GL46C.glAttachShader(program, fs);
        GL46C.glLinkProgram(program);
        GL46C.glDetachShader(program, vs);
        GL46C.glDeleteShader(vs);
        if (gs != 0) {
            GL46C.glDetachShader(program, gs);
            GL46C.glDeleteShader(gs);
        }

        GL46C.glDetachShader(program, fs);
        GL46C.glDeleteShader(fs);
        if (GL46C.glGetProgrami(program, GL46C.GL_LINK_STATUS) != GL46C.GL_TRUE) {
            String log = GL46C.glGetProgramInfoLog(program);
            GL46C.glDeleteProgram(program);
            throw new IllegalStateException("Shader program " + name + " did not link:\n" + log);
        }

        return new Shader(name, program);
    }

    /** Builds a compute program from a file under {@code /shaders/}, with the given preprocessor defines. */
    public static Shader loadCompute(String name, String file, String... defines) {
        int program = GL46C.glCreateProgram();
        int cs = compile(GL46C.GL_COMPUTE_SHADER, file, defines);
        GL46C.glAttachShader(program, cs);
        GL46C.glLinkProgram(program);
        GL46C.glDetachShader(program, cs);
        GL46C.glDeleteShader(cs);
        if (GL46C.glGetProgrami(program, GL46C.GL_LINK_STATUS) != GL46C.GL_TRUE) {
            String log = GL46C.glGetProgramInfoLog(program);
            GL46C.glDeleteProgram(program);
            throw new IllegalStateException("Shader program " + name + " did not link:\n" + log);
        }

        return new Shader(name, program);
    }

    private static int compile(int type, String file, String[] defines) {
        StringBuilder source = new StringBuilder();
        List<String> files = new ArrayList<>();
        append(source, "/shaders/" + file, defines, new HashSet<>(), files);
        int shader = GL46C.glCreateShader(type);
        GL46C.glShaderSource(shader, source);
        GL46C.glCompileShader(shader);
        if (GL46C.glGetShaderi(shader, GL46C.GL_COMPILE_STATUS) != GL46C.GL_TRUE) {
            String log = GL46C.glGetShaderInfoLog(shader);
            GL46C.glDeleteShader(shader);
            StringBuilder legend = new StringBuilder();
            for (int i = 0; i < files.size(); i++) {
                legend.append("\n  source ").append(i).append(": ").append(files.get(i));
            }

            throw new IllegalStateException("Shader " + file + " did not compile:\n" + log + "Sources:" + legend);
        }

        return shader;
    }

    /**
     * Appends a shader file to the source, with its includes in their places. Each file is its own source string
     * number for the compiler's messages ({@code #line} sets it), so an error names the file and the line in it.
     */
    private static void append(StringBuilder out, String path, String[] defines, Set<String> included, List<String> files) {
        if (files.size() > 32) {
            throw new IllegalStateException("Too many shader includes, or includes in a loop: " + files);
        }

        int number = files.size();
        files.add(path);
        if (number > 0) {
            out.append("#line 1 ").append(number).append('\n');
        }

        String[] lines = read(path).split("\n", -1);
        for (int i = 0; i < lines.length; i++) {
            String line = lines[i];
            String trimmed = line.trim();
            if (trimmed.startsWith("#include")) {
                int a = trimmed.indexOf('"');
                int b = trimmed.lastIndexOf('"');
                if (a < 0 || b <= a) {
                    throw new IllegalStateException("Bad shader include in " + path + ": " + line);
                }

                String name = trimmed.substring(a + 1, b);
                if (included.add(name)) {
                    append(out, "/shaders/include/" + name, null, included, files);
                }

                out.append("#line ").append(i + 2).append(' ').append(number).append('\n');
            } else {
                out.append(line).append('\n');
                if (defines != null && trimmed.startsWith("#version")) {
                    for (String define : defines) {
                        out.append("#define ").append(define).append('\n');
                    }

                    out.append("#line ").append(i + 2).append(' ').append(number).append('\n');
                }
            }
        }
    }

    private static String read(String path) {
        InputStream in = Shader.class.getResourceAsStream(path);
        if (in == null) {
            throw new IllegalStateException("Missing shader file " + path);
        }

        StringBuilder text = new StringBuilder();
        try (BufferedReader reader = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            String line;
            while ((line = reader.readLine()) != null) {
                text.append(line).append('\n');
            }
        } catch (IOException e) {
            throw new IllegalStateException("Cannot read shader file " + path, e);
        }

        return text.toString();
    }

    public String name() {
        return this.name;
    }

    /** Makes this the program draws use. */
    public void use() {
        if (current != this.program) {
            GL46C.glUseProgram(this.program);
            current = this.program;
        }
    }

    /** Forgets which program is in use, after code that switched programs behind this class's back. */
    static void forgetCurrent() {
        current = -1;
    }

    /** A uniform's location, or -1 if the program has no such uniform (or the compiler removed it as unused). */
    public int location(String uniform) {
        Integer location = this.locations.get(uniform);
        if (location == null) {
            location = GL46C.glGetUniformLocation(this.program, uniform);
            this.locations.put(uniform, location);
        }

        return location;
    }

    // The setters below apply to this program, which must be in use.

    public void setInt(String uniform, int value) {
        int location = this.location(uniform);
        if (location >= 0) {
            GL46C.glUniform1i(location, value);
        }
    }

    public void setFloat(String uniform, float value) {
        int location = this.location(uniform);
        if (location >= 0) {
            GL46C.glUniform1f(location, value);
        }
    }

    public void setVec2(String uniform, float x, float y) {
        int location = this.location(uniform);
        if (location >= 0) {
            GL46C.glUniform2f(location, x, y);
        }
    }

    public void setVec3(String uniform, float x, float y, float z) {
        int location = this.location(uniform);
        if (location >= 0) {
            GL46C.glUniform3f(location, x, y, z);
        }
    }

    public void setVec4(String uniform, float x, float y, float z, float w) {
        int location = this.location(uniform);
        if (location >= 0) {
            GL46C.glUniform4f(location, x, y, z, w);
        }
    }

    public void setMat3(String uniform, float[] columns) {
        int location = this.location(uniform);
        if (location >= 0) {
            GL46C.glUniformMatrix3fv(location, false, columns);
        }
    }

    public void setMat4(String uniform, Matrix4f matrix) {
        int location = this.location(uniform);
        if (location >= 0) {
            try (MemoryStack stack = MemoryStack.stackPush()) {
                FloatBuffer buffer = stack.mallocFloat(16);
                matrix.store(buffer);
                buffer.flip();
                GL46C.glUniformMatrix4fv(location, false, buffer);
            }
        }
    }

    public void delete() {
        GL46C.glDeleteProgram(this.program);
    }
}
