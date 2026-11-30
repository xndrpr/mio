<script lang="ts">
  /** The Mio wordmark (white, transparent PNG cropped to its exact bounds: 939×403). */
  let { height = 22 }: { height?: number } = $props();
</script>

<img class="logo" src="/mio-wordmark.png" alt="Mio" height={height} width={Math.round((height * 939) / 403)} draggable="false" />

<style>
  .logo {
    display: block;
  }
</style>
